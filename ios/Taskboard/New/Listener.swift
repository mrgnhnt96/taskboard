import AVFoundation
import Foundation
import Speech

enum Heard: Equatable, Sendable {
    /// Everything said since the last `kept`, as it's understood so far.
    case words(String)
    /// How loud it is, from 0 to 1.
    case level(Double)
    /// The words so far won't change any more. The next ones start afresh.
    case kept
    /// It stopped by itself.
    case ended
}

enum ListenError: Error, Equatable {
    /// The owner doesn't let the app use the microphone, or speech recognition.
    case denied
    case unavailable
}

/// Turns what the owner says into words.
@MainActor protocol Listener: AnyObject {
    func start(_ hear: @escaping @MainActor (Heard) -> Void) async throws(ListenError)
    /// Forgets what's been said so far, and goes on listening.
    func again()
    func stop()
}

/// The iPhone's own speech recognition, on the phone itself where the language allows.
@MainActor
final class SpeechListener: Listener {
    private let engine = AVAudioEngine()
    private let feed = Feed()
    private let recognizer = SFSpeechRecognizer()
    private var task: SFSpeechRecognitionTask?
    private var hear: (@MainActor (Heard) -> Void)?
    private var interruptions: Task<Void, Never>?
    private var last = ""
    /// Counts the recognitions, so a late answer of one that was let go isn't taken for the next one's.
    private var round = 0

    func start(_ hear: @escaping @MainActor (Heard) -> Void) async throws(ListenError) {
        guard await Self.mayListen() else { throw .denied }
        guard let recognizer, recognizer.isAvailable else { throw .unavailable }
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.record, mode: .measurement, options: .duckOthers)
            try session.setActive(true, options: .notifyOthersOnDeactivation)
            let input = engine.inputNode, format = input.outputFormat(forBus: 0)
            guard format.sampleRate > 0, format.channelCount > 0 else { throw ListenError.unavailable }
            input.removeTap(onBus: 0)
            feed.tell = { [weak self] level in Task { @MainActor in self?.hear?(.level(level)) } }
            input.installTap(onBus: 0, bufferSize: 1024, format: format, block: feed.take)
            engine.prepare()
            try engine.start()
        } catch {
            stop()
            throw .unavailable
        }
        self.hear = hear
        interruptions = Task { [weak self] in
            for await _ in NotificationCenter.default.notifications(named: AVAudioSession.interruptionNotification).map({ _ in () }) { self?.end() }
        }
        recognize()
    }

    func again() {
        guard hear != nil else { return }
        recognize()
    }

    func stop() {
        round += 1
        hear = nil
        interruptions?.cancel()
        interruptions = nil
        if engine.isRunning { engine.stop() }
        engine.inputNode.removeTap(onBus: 0)
        feed.request = nil
        task?.cancel()
        task = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func end() {
        let hear = hear
        stop()
        hear?(.ended)
    }

    private func recognize() {
        guard let recognizer else { return }
        round += 1
        last = ""
        task?.cancel()
        let request = SFSpeechAudioBufferRecognitionRequest(), round = round
        request.shouldReportPartialResults = true
        request.addsPunctuation = true
        request.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        feed.request = request
        task = recognizer.recognitionTask(with: request) { [weak self] result, error in
            let words = result?.bestTranscription.formattedString, isOver = error != nil || result?.isFinal == true
            Task { @MainActor in self?.took(words, isOver: isOver, round: round) }
        }
    }

    private func took(_ words: String?, isOver: Bool, round: Int) {
        guard round == self.round, let hear else { return }
        if let words, !words.isEmpty {
            // On the phone itself, a pause can start the text over.
            if Self.startsOver(last, words) { hear(.kept) }
            last = words
            hear(.words(words))
        }
        guard isOver else { return }
        // One recognition lasts about a minute. Nothing said in all of it: the owner is done.
        if last.isEmpty { return end() }
        hear(.kept)
        recognize()
    }

    /// Whether a transcript follows on the one before rather than correcting it.
    nonisolated static func startsOver(_ old: String, _ new: String) -> Bool {
        guard new.count * 2 < old.count else { return false }
        return old.lowercased().prefix(4) != new.lowercased().prefix(4)
    }

    private static func mayListen() async -> Bool {
        guard await AVAudioApplication.requestRecordPermission() else { return false }
        return await speechStatus() == .authorized
    }

    /// Answered on a thread of its own, so the closure can't be the main actor's.
    private nonisolated static func speechStatus() async -> SFSpeechRecognizerAuthorizationStatus {
        await withCheckedContinuation { done in SFSpeechRecognizer.requestAuthorization { done.resume(returning: $0) } }
    }
}

/// Hands the microphone's sound to the recognition that's on. The audio thread calls it.
private final class Feed: @unchecked Sendable {
    private let lock = NSLock()
    private var current: SFSpeechAudioBufferRecognitionRequest?
    /// Set before the tap is.
    var tell: @Sendable (Double) -> Void = { _ in }

    var request: SFSpeechAudioBufferRecognitionRequest? {
        get { lock.withLock { current } }
        set {
            let old = lock.withLock {
                defer { current = newValue }
                return current
            }
            old?.endAudio()
        }
    }

    @Sendable func take(_ sound: AVAudioPCMBuffer, _: AVAudioTime) {
        request?.append(sound)
        guard let samples = sound.floatChannelData?[0], sound.frameLength > 0 else { return }
        var sum: Float = 0
        for place in 0..<Int(sound.frameLength) { sum += samples[place] * samples[place] }
        let loudness = 20 * log10(max(sum / Float(sound.frameLength), 1e-10).squareRoot())
        // From a quiet room to someone talking close by.
        tell(Double(min(max((loudness + 50) / 40, 0), 1)))
    }
}
