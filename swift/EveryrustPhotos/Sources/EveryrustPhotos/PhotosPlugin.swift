import AVFoundation
import EveryrustUI
import ImageIO
import PhotosUI
import UniformTypeIdentifiers

/// The iOS part of the crate `everyrust_photos`: `EveryrustApp(plugins: [PhotosPlugin()])`.
public struct PhotosPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        // Those of the last time.
        try? FileManager.default.removeItem(at: PhotoFile.folder)
        registry.call("everyrust_photos.pick", pick)
        registry.call("everyrust_photos.pick_videos", pickVideos)
        registry.call("everyrust_photos.pick_media", pickMedia)
        registry.call("everyrust_photos.take", take)
        registry.call("everyrust_photos.read") { (photo: ReadPhoto) -> Data in
            try await PhotoFile.read(photo.url)
        }
    }

    private func pick(_ wanted: PickPhotos) async throws -> [Photo] {
        var photos: [Photo] = []
        // One after the other, because a photo needs a lot of memory.
        for provider in try await picked(.images, max: wanted.max) {
            photos.append(try await PhotoFile.copy(provider, side: wanted.side))
        }
        return photos
    }

    private func pickVideos(_ wanted: PickVideos) async throws -> [VideoFile] {
        var videos: [VideoFile] = []
        for provider in try await picked(.videos, max: wanted.max) {
            videos.append(try await PhotoFile.copyVideo(provider))
        }
        return videos
    }

    private func pickMedia(_ wanted: PickMedia) async throws -> [Media] {
        var media: [Media] = []
        for provider in try await picked(.any(of: [.images, .videos]), max: wanted.max) {
            // A Live Photo is a photo, even though it moves.
            if provider.hasItemConformingToTypeIdentifier(UTType.movie.identifier) {
                media.append(Media(video: try await PhotoFile.copyVideo(provider)))
            } else {
                media.append(Media(photo: try await PhotoFile.copy(provider, side: wanted.side)))
            }
        }
        return media
    }

    /// Opens the picker. It runs outside of the app, so the app needs no permission.
    private func picked(_ filter: PHPickerFilter, max: Int) async throws -> [NSItemProvider] {
        guard let screen = PluginRegistry.screen else { throw PluginUnavailable() }
        var configuration = PHPickerConfiguration()
        configuration.filter = filter
        configuration.selection = .ordered
        configuration.selectionLimit = max
        // A video stays as it is, and is not made into another format first, which takes long.
        configuration.preferredAssetRepresentationMode = .current
        return await Picking().run(configuration, on: screen)
    }

    private func take(_ wanted: TakePhoto) async throws -> Photo? {
        // Without this text, iOS stops the app when it asks the user.
        guard Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil
        else { throw NoReason() }
        guard UIImagePickerController.isSourceTypeAvailable(.camera),
            let screen = PluginRegistry.screen
        else { throw PluginUnavailable() }
        // The camera itself would open without a picture. This asks only the first time.
        guard await AVCaptureDevice.requestAccess(for: .video) else { throw PluginDenied() }
        guard let image = await Taking().run(on: screen) else { return nil }
        return try await PhotoFile.copy(image, side: wanted.side)
    }
}

/// Waits until the user is done with the camera.
@MainActor
private final class Taking: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    private var done: CheckedContinuation<UIImage?, Never>?

    func run(on screen: UIViewController) async -> UIImage? {
        let camera = UIImagePickerController()
        camera.sourceType = .camera
        camera.modalPresentationStyle = .fullScreen
        camera.delegate = self
        return await withCheckedContinuation {
            done = $0
            screen.present(camera, animated: true)
        }
    }

    func imagePickerController(
        _ camera: UIImagePickerController,
        didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        finish(camera, info[.originalImage] as? UIImage)
    }

    func imagePickerControllerDidCancel(_ camera: UIImagePickerController) {
        finish(camera, nil)
    }

    private func finish(_ camera: UIImagePickerController, _ image: UIImage?) {
        camera.dismiss(animated: true)
        done?.resume(returning: image)
        done = nil
    }
}

/// Waits until the user is done with the picker.
@MainActor
private final class Picking: NSObject, PHPickerViewControllerDelegate,
    UIAdaptivePresentationControllerDelegate
{
    private var picked: [NSItemProvider] = []
    private var done: CheckedContinuation<Void, Never>?

    func run(
        _ configuration: PHPickerConfiguration, on screen: UIViewController
    ) async -> [NSItemProvider] {
        let picker = PHPickerViewController(configuration: configuration)
        picker.delegate = self
        picker.presentationController?.delegate = self
        await withCheckedContinuation {
            done = $0
            screen.present(picker, animated: true)
        }
        return picked
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        finish(results.map(\.itemProvider))
    }

    /// The user pulled it down.
    func presentationControllerDidDismiss(_ controller: UIPresentationController) {
        finish([])
    }

    private func finish(_ providers: [NSItemProvider]) {
        guard let done else { return }
        self.done = nil
        picked = providers
        done.resume()
    }
}

private enum PhotoFile {
    static let folder = FileManager.default.temporaryDirectory
        .appending(path: "everyrust_photos", directoryHint: .isDirectory)

    /// Makes an upright and smaller copy. The photo can come from iCloud first.
    @MainActor
    static func copy(_ provider: NSItemProvider, side: Int) async throws -> Photo {
        try await withCheckedThrowingContinuation { continuation in
            // The file is there only until this function ends.
            _ = provider.loadFileRepresentation(for: .image) { file, _, error in
                continuation.resume(
                    with: Result {
                        guard let file else { throw error ?? NotReadable() }
                        return try copy(file, side: side)
                    })
            }
        }
    }

    private static func copy(_ file: URL, side: Int) throws -> Photo {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
            let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        else { throw NotReadable() }
        return try save(UIImage(cgImage: image), width: image.width, height: image.height)
    }

    /// The same for a photo of the camera, which has its size in points and can lie on its side.
    @concurrent
    static func copy(_ photo: UIImage, side: Int) async throws -> Photo {
        let (width, height) = (photo.size.width * photo.scale, photo.size.height * photo.scale)
        let scale = min(1, CGFloat(side) / max(width, height, 1))
        return try save(
            photo, width: max(1, Int((width * scale).rounded())),
            height: max(1, Int((height * scale).rounded())))
    }

    private static func save(_ photo: UIImage, width: Int, height: Int) throws -> Photo {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        // Colours that every screen has, and nothing that you can see through.
        format.preferredRange = .standard
        format.opaque = true
        let area = CGRect(x: 0, y: 0, width: width, height: height)
        let renderer = UIGraphicsImageRenderer(size: area.size, format: format)
        let data = renderer.jpegData(withCompressionQuality: 0.85) { context in
            UIColor.white.setFill()
            context.fill(area)
            // Upright, also if the photo is not.
            photo.draw(in: area)
        }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let copy = folder.appending(path: "\(UUID().uuidString).jpg")
        try data.write(to: copy)
        return Photo(url: copy.absoluteString, width: width, height: height)
    }

    /// Copies the video as it is. It can come from iCloud first.
    @MainActor
    static func copyVideo(_ provider: NSItemProvider) async throws -> VideoFile {
        let copy: URL = try await withCheckedThrowingContinuation { continuation in
            // The file is there only until this function ends.
            _ = provider.loadFileRepresentation(for: .movie) { file, _, error in
                continuation.resume(
                    with: Result {
                        guard let file else { throw error ?? NotReadable() }
                        try FileManager.default.createDirectory(
                            at: folder, withIntermediateDirectories: true)
                        let copy = folder.appending(path: UUID().uuidString)
                            .appendingPathExtension(file.pathExtension)
                        try FileManager.default.copyItem(at: file, to: copy)
                        return copy
                    })
            }
        }
        return try await video(copy)
    }

    /// The size of the video as it is shown, and how long it plays.
    @concurrent
    private static func video(_ file: URL) async throws -> VideoFile {
        let asset = AVURLAsset(url: file)
        let duration = try await asset.load(.duration)
        var (width, height) = (0, 0)
        if let track = try await asset.loadTracks(withMediaType: .video).first {
            let (size, turn) = try await track.load(.naturalSize, .preferredTransform)
            // A video that was taken upright is often stored on its side, with a turn.
            let shown = size.applying(turn)
            width = Int(abs(shown.width).rounded())
            height = Int(abs(shown.height).rounded())
        }
        let seconds = duration.isNumeric ? duration.seconds : 0
        let size = try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        return VideoFile(
            url: file.absoluteString, width: width, height: height,
            duration: Int((seconds * 1000).rounded()), size: size)
    }

    /// Reads one of the copies, and no other file.
    @concurrent
    static func read(_ url: String) async throws -> Data {
        guard let name = URL(string: url)?.lastPathComponent else { throw NotReadable() }
        return try Data(contentsOf: folder.appending(path: name))
    }
}

private struct NotReadable: LocalizedError {
    var errorDescription: String? { "this photo can't be read" }
}

private struct NoReason: LocalizedError {
    var errorDescription: String? {
        "Info.plist needs NSCameraUsageDescription, which says what the camera is for"
    }
}

// The same fields as in Rust.

private struct PickPhotos: Decodable {
    let max: Int
    let side: Int
}

private struct PickVideos: Decodable { let max: Int }

private struct PickMedia: Decodable {
    let max: Int
    let side: Int
}

private struct TakePhoto: Decodable { let side: Int }

private struct ReadPhoto: Decodable { let url: String }

private struct Photo: Encodable, Sendable {
    let url: String
    let width: Int
    let height: Int
}

private struct VideoFile: Encodable, Sendable {
    let url: String
    let width: Int
    let height: Int
    /// In milliseconds.
    let duration: Int
    /// In bytes.
    let size: Int
}

/// One of the two. Rust reads `{"photo": ...}` or `{"video": ...}`.
private struct Media: Encodable, Sendable {
    var photo: Photo? = nil
    var video: VideoFile? = nil
}
