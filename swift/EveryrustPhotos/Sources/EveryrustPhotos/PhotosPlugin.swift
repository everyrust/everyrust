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
        registry.call("everyrust_photos.read") { (photo: ReadPhoto) -> Data in
            try await PhotoFile.read(photo.url)
        }
    }

    private func pick(_ wanted: PickPhotos) async throws -> [Photo] {
        guard let screen = PluginRegistry.screen else { throw PluginUnavailable() }
        // It runs outside of the app, so the app needs no permission.
        var configuration = PHPickerConfiguration()
        configuration.filter = .images
        configuration.selection = .ordered
        configuration.selectionLimit = wanted.max
        configuration.preferredAssetRepresentationMode = .current
        var photos: [Photo] = []
        // One after the other, because a photo needs a lot of memory.
        for provider in await Picking().run(configuration, on: screen) {
            photos.append(try await PhotoFile.copy(provider, side: wanted.side))
        }
        return photos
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
            let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
            // Colours that every screen has, and nothing that you can see through.
            let context = CGContext(
                data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { throw NotReadable() }
        let area = CGRect(x: 0, y: 0, width: image.width, height: image.height)
        context.setFillColor(red: 1, green: 1, blue: 1, alpha: 1)
        context.fill(area)
        context.draw(image, in: area)

        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let copy = folder.appending(path: "\(UUID().uuidString).jpg")
        let quality = [kCGImageDestinationLossyCompressionQuality: 0.85]
        guard let image = context.makeImage(),
            let output = CGImageDestinationCreateWithURL(
                copy as CFURL, UTType.jpeg.identifier as CFString, 1, nil)
        else { throw NotReadable() }
        CGImageDestinationAddImage(output, image, quality as CFDictionary)
        guard CGImageDestinationFinalize(output) else { throw NotReadable() }
        return Photo(url: copy.absoluteString, width: image.width, height: image.height)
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

// The same fields as in Rust.

private struct PickPhotos: Decodable {
    let max: Int
    let side: Int
}

private struct ReadPhoto: Decodable { let url: String }

private struct Photo: Encodable, Sendable {
    let url: String
    let width: Int
    let height: Int
}
