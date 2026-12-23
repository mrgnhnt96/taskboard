@preconcurrency import AVFoundation
@preconcurrency import Flutter
import UIKit

/// Shows what the camera sees, and tells Dart of every QR code in it.
@MainActor
final class CameraChannel: NSObject, @preconcurrency FlutterPlatformViewFactory {
    static let name = "com.mrgnhnt.taskboard/camera"

    private let channel: FlutterMethodChannel

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: Self.name, binaryMessenger: messenger)
        super.init()
        channel.setMethodCallHandler { call, answer in
            guard call.method == "ask" else { return answer(FlutterMethodNotImplemented) }
            // A simulator has none.
            guard AVCaptureDevice.default(for: .video) != nil else { return answer("missing") }
            Task { @MainActor in answer(await AVCaptureDevice.requestAccess(for: .video) ? "allowed" : "refused") }
        }
    }

    func create(withFrame _: CGRect, viewIdentifier _: Int64, arguments _: Any?) -> any FlutterPlatformView {
        CameraPicture { [channel] text in channel.invokeMethod("found", arguments: text) }
    }
}

private final class CameraPicture: NSObject, FlutterPlatformView {
    private let camera: CameraView

    init(_ found: @escaping @MainActor (String) -> Void) { camera = CameraView(found) }

    func view() -> UIView { camera }

    // Flutter lets go of it once the screen has closed.
    deinit { camera.stop() }
}

private final class CameraView: UIView, AVCaptureMetadataOutputObjectsDelegate {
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
        guard let camera = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: camera),
              capture.canAddInput(input) else { return }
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

    nonisolated func stop() { queue.async { [capture] in capture.stopRunning() } }

    nonisolated func metadataOutput(
        _: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from _: AVCaptureConnection
    ) {
        let texts = objects.compactMap { ($0 as? AVMetadataMachineReadableCodeObject)?.stringValue }
        MainActor.assumeIsolated { texts.forEach(found) }
    }
}
