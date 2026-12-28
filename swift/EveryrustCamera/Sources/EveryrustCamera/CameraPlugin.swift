import AVFoundation
import EveryrustUI
import ImageIO
import OSLog
import SwiftUI
import UniformTypeIdentifiers

/// The iOS part of the crate `everyrust_camera`: `EveryrustApp(plugins: [CameraPlugin()])`.
///
/// It needs `NSCameraUsageDescription` in `Info.plist`.
public struct CameraPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        // Those of the last time.
        try? FileManager.default.removeItem(at: PhotoFile.folder)
        registry.view("everyrust_camera.camera") {
            (camera: CameraInput, send: @escaping @MainActor (CameraEvent) -> Void) in
            CameraView(camera: camera, send: send)
        }
        registry.call("everyrust_camera.capture") { (wanted: Capture) -> Photo in
            guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized else {
                throw PluginDenied()
            }
            guard let camera = Running.camera else { throw NotOn() }
            return try await camera.capture(side: wanted.side)
        }
        registry.call("everyrust_camera.read") { (photo: ReadPhoto) -> Data in
            let url = photo.url
            return try await Task.detached { try PhotoFile.read(url) }.value
        }
    }
}

private let log = Logger(subsystem: "everyrust", category: "camera")

/// The camera that is on, which a photo comes from. The one that started last.
@MainActor
private enum Running {
    static weak var camera: CameraModel?
}

/// The live picture, in the layout of the app. The camera is on while the view is on the screen
/// and the app is not in the background.
private struct CameraView: View {
    let camera: CameraInput
    let send: @MainActor (CameraEvent) -> Void
    @StateObject private var model = CameraModel()
    @Environment(\.scenePhase) private var phase

    var body: some View {
        Preview(view: model.preview)
            .aspectRatio(CGFloat(camera.width) / CGFloat(camera.height), contentMode: .fit)
            .accessibilityElement()
            .accessibilityLabel(camera.label)
            .accessibilityAddTraits(.isImage)
            // When the view appears, when the app wants the other camera, and when the app comes
            // back from the background. SwiftUI cancels it when the view disappears.
            .task(id: Wanted(facing: camera.facing, isBackground: phase == .background)) {
                if phase == .background {
                    model.stop()
                } else {
                    await turnOn()
                }
            }
            .onDisappear { model.stop() }
    }

    private func turnOn() async {
        // Without this text, iOS stops the app when it asks the user.
        guard Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil else {
            log.error("Info.plist needs NSCameraUsageDescription, which says what the camera is for")
            send(.unavailable)
            return
        }
        // The user opened this screen for the camera, so this is the time to ask. iOS asks only
        // once.
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: break
        case .notDetermined:
            guard await AVCaptureDevice.requestAccess(for: .video) else {
                send(.denied)
                return
            }
        default:
            send(.denied)
            return
        }
        // The user left the screen while iOS asked.
        guard !Task.isCancelled else { return }
        let event = await model.start(camera.facing)
        guard !Task.isCancelled else { return }
        if event == .started { Running.camera = model }
        send(event)
    }
}

private struct Wanted: Equatable {
    let facing: Facing
    let isBackground: Bool
}

/// The session of one view, and its picture.
@MainActor
private final class CameraModel: ObservableObject {
    let preview = PreviewView()
    private let session = CameraSession()
    private var coordinator: AVCaptureDevice.RotationCoordinator?
    private var observation: NSKeyValueObservation?

    init() {
        preview.previewLayer.session = session.session
        // Fills the view, as the Camera app does.
        preview.previewLayer.videoGravity = .resizeAspectFill
    }

    func start(_ facing: Facing) async -> CameraEvent {
        // The work goes to the queue of the session right away, so a `stop` after it comes after it.
        let isOn = await withCheckedContinuation { done in
            session.start(facing) { done.resume(returning: $0) }
        }
        guard isOn, let device = session.device else { return .unavailable }
        turn(with: device)
        return .started
    }

    func stop() {
        session.stop()
        if Running.camera === self { Running.camera = nil }
    }

    func capture(side: Int) async throws -> Photo {
        // Upright, as the user holds the phone.
        let angle = coordinator?.videoRotationAngleForHorizonLevelCapture
        return try await withCheckedThrowingContinuation { done in
            session.capture(angle: angle, side: side) { done.resume(with: $0) }
        }
    }

    /// Keeps the picture upright when the user turns the phone.
    private func turn(with device: AVCaptureDevice) {
        guard coordinator?.device !== device else { return }
        let coordinator = AVCaptureDevice.RotationCoordinator(
            device: device, previewLayer: preview.previewLayer)
        self.coordinator = coordinator
        observation = Self.watch(coordinator) { [weak preview] angle in
            Task { @MainActor [preview] in preview?.turn(angle) }
        }
    }

    /// Outside of the main actor, because KVO can call it on any thread.
    nonisolated private static func watch(
        _ coordinator: AVCaptureDevice.RotationCoordinator,
        _ turn: @escaping @Sendable (CGFloat) -> Void
    ) -> NSKeyValueObservation {
        coordinator.observe(
            \.videoRotationAngleForHorizonLevelPreview, options: [.initial, .new]
        ) { _, change in
            if let angle = change.newValue { turn(angle) }
        }
    }
}

private struct Preview: UIViewRepresentable {
    let view: PreviewView

    func makeUIView(context: Context) -> PreviewView { view }

    func updateUIView(_ view: PreviewView, context: Context) {}
}

/// A view whose layer is the picture of the camera.
private final class PreviewView: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

    var previewLayer: AVCaptureVideoPreviewLayer {
        // It is always one, because of `layerClass`.
        layer as! AVCaptureVideoPreviewLayer
    }

    func turn(_ angle: CGFloat) {
        guard let connection = previewLayer.connection,
            connection.isVideoRotationAngleSupported(angle)
        else { return }
        connection.videoRotationAngle = angle
    }
}

/// `AVCaptureSession` blocks while it starts and stops, so all its work is on its own queue, one
/// thing after the other. Only that queue changes the fields.
private final class CameraSession: @unchecked Sendable {
    let session = AVCaptureSession()
    private let photos = AVCapturePhotoOutput()
    private let queue = DispatchQueue(label: "everyrust_camera")
    private var input: AVCaptureDeviceInput?
    private var facing: Facing?
    /// Read on the main thread after `start` answers.
    private(set) var device: AVCaptureDevice?

    /// Answers whether the camera is on.
    func start(_ facing: Facing, done: @escaping @Sendable (Bool) -> Void) {
        queue.async { [self] in
            if self.facing != facing {
                self.facing = facing
                use(facing)
            }
            guard input != nil else {
                done(false)
                return
            }
            if !session.isRunning { session.startRunning() }
            done(session.isRunning)
        }
    }

    func stop() {
        queue.async { [self] in
            if session.isRunning { session.stopRunning() }
        }
    }

    func capture(
        angle: CGFloat?, side: Int, done: @escaping @Sendable (Result<Photo, any Error>) -> Void
    ) {
        queue.async { [self] in
            guard session.isRunning, let connection = photos.connection(with: .video) else {
                done(.failure(NotOn()))
                return
            }
            if let angle, connection.isVideoRotationAngleSupported(angle) {
                connection.videoRotationAngle = angle
            }
            photos.capturePhoto(with: AVCapturePhotoSettings(), delegate: Shot(side: side, done: done))
        }
    }

    /// Changes to the camera of `facing`. Without one, there is no input.
    private func use(_ facing: Facing) {
        session.beginConfiguration()
        defer { session.commitConfiguration() }
        session.sessionPreset = .photo
        if let input { session.removeInput(input) }
        input = nil
        device = nil
        // The first one that the device has. The ones with several lenses change to the right one
        // by themselves, such as for a close picture.
        let found = AVCaptureDevice.DiscoverySession(
            deviceTypes: [
                .builtInTripleCamera, .builtInDualWideCamera, .builtInDualCamera,
                .builtInWideAngleCamera,
            ],
            mediaType: .video, position: facing == .front ? .front : .back
        ).devices.first
        guard let found, let input = try? AVCaptureDeviceInput(device: found),
            session.canAddInput(input)
        else { return }
        session.addInput(input)
        self.input = input
        device = found
        if !session.outputs.contains(photos), session.canAddOutput(photos) {
            session.addOutput(photos)
        }
    }
}

/// Waits for one photo, and saves it.
private final class Shot: NSObject, AVCapturePhotoCaptureDelegate, @unchecked Sendable {
    private let side: Int
    private let done: @Sendable (Result<Photo, any Error>) -> Void
    private var isAnswered = false
    /// The photo output keeps only a weak reference to its delegate.
    private var kept: Shot?

    init(side: Int, done: @escaping @Sendable (Result<Photo, any Error>) -> Void) {
        self.side = side
        self.done = done
        super.init()
        kept = self
    }

    func photoOutput(
        _ output: AVCapturePhotoOutput, didFinishProcessingPhoto photo: AVCapturePhoto,
        error: (any Error)?
    ) {
        answer(
            Result {
                if let error { throw error }
                guard let file = photo.fileDataRepresentation() else { throw NotReadable() }
                return try PhotoFile.save(file, side: side)
            })
    }

    /// Always the last one, also when there is no photo.
    func photoOutput(
        _ output: AVCapturePhotoOutput,
        didFinishCaptureFor resolvedSettings: AVCaptureResolvedPhotoSettings, error: (any Error)?
    ) {
        answer(.failure(error ?? NotReadable()))
        kept = nil
    }

    private func answer(_ result: Result<Photo, any Error>) {
        guard !isAnswered else { return }
        isAnswered = true
        done(result)
    }
}

private enum PhotoFile {
    static let folder = FileManager.default.temporaryDirectory
        .appending(path: "everyrust_camera", directoryHint: .isDirectory)

    /// An upright and smaller copy as a JPEG file, without what the camera wrote in it.
    static func save(_ file: Data, side: Int) throws -> Photo {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        guard let source = CGImageSourceCreateWithData(file as CFData, nil),
            let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        else { throw NotReadable() }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let copy = folder.appending(path: "\(UUID().uuidString).jpg")
        guard
            let destination = CGImageDestinationCreateWithURL(
                copy as CFURL, UTType.jpeg.identifier as CFString, 1, nil)
        else { throw NotReadable() }
        let quality: [CFString: Any] = [kCGImageDestinationLossyCompressionQuality: 0.85]
        CGImageDestinationAddImage(destination, image, quality as CFDictionary)
        guard CGImageDestinationFinalize(destination) else { throw NotReadable() }
        return Photo(url: copy.absoluteString, width: image.width, height: image.height)
    }

    /// Reads one of the copies, and no other file.
    static func read(_ url: String) throws -> Data {
        guard let name = URL(string: url)?.lastPathComponent else { throw NotReadable() }
        return try Data(contentsOf: folder.appending(path: name))
    }
}

private struct NotOn: LocalizedError {
    var errorDescription: String? { "no camera is on the screen" }
}

private struct NotReadable: LocalizedError {
    var errorDescription: String? { "the photo can't be read" }
}

// The same fields as in Rust.

private enum Facing: String, Decodable, Sendable {
    case back, front
}

private struct CameraInput: Decodable {
    let label: String
    let facing: Facing
    let width: Int
    let height: Int
}

private enum CameraEvent: String, Encodable {
    case started, denied, unavailable
}

private struct Capture: Decodable { let side: Int }

private struct ReadPhoto: Decodable { let url: String }

private struct Photo: Encodable, Sendable {
    let url: String
    let width: Int
    let height: Int
}
