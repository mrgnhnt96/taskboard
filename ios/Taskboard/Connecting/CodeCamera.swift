@preconcurrency import AVFoundation
import SwiftUI

/// Whether the app may look through the camera.
enum CameraAccess {
    case allowed, refused
    /// A simulator has none.
    case missing

    static func ask() async -> CameraAccess {
        guard AVCaptureDevice.default(for: .video) != nil else { return .missing }
        return await AVCaptureDevice.requestAccess(for: .video) ? .allowed : .refused
    }
}

/// What the camera sees. Tells of every QR code in it.
struct CodeCamera: UIViewRepresentable {
    let found: @MainActor (String) -> Void

    func makeUIView(context _: Context) -> CameraView { CameraView(found) }
    func updateUIView(_: CameraView, context _: Context) {}
    static func dismantleUIView(_ view: CameraView, coordinator _: ()) { view.stop() }
}

final class CameraView: UIView, AVCaptureMetadataOutputObjectsDelegate {
    private let found: @MainActor (String) -> Void
    private let capture = AVCaptureSession()
    /// Starting and stopping the camera takes a while, so neither is done on the main thread.
    private let queue = DispatchQueue(label: "camera")
    private var turns: AVCaptureDevice.RotationCoordinator?
    private var turning: NSKeyValueObservation?

    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
    private var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }

    init(_ found: @escaping @MainActor (String) -> Void) {
        self.found = found
        super.init(frame: .zero)
        guard let camera = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: camera), capture.canAddInput(input) else { return }
        capture.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard capture.canAddOutput(output) else { return }
        capture.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]
        preview.session = capture
        preview.videoGravity = .resizeAspectFill
        let turns = AVCaptureDevice.RotationCoordinator(device: camera, previewLayer: preview)
        self.turns = turns
        turning = turns.observe(\.videoRotationAngleForHorizonLevelPreview, options: [.initial, .new]) { [weak self] turns, _ in
            let angle = turns.videoRotationAngleForHorizonLevelPreview
            Task { @MainActor in self?.preview.connection?.videoRotationAngle = angle }
        }
        queue.async { [capture] in capture.startRunning() }
    }

    @available(*, unavailable) required init?(coder _: NSCoder) { fatalError() }

    func stop() { queue.async { [capture] in capture.stopRunning() } }

    nonisolated func metadataOutput(_: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from _: AVCaptureConnection) {
        let texts = objects.compactMap { ($0 as? AVMetadataMachineReadableCodeObject)?.stringValue }
        MainActor.assumeIsolated { texts.forEach(found) }
    }
}
