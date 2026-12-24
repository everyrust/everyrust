import ImageIO
import SwiftUI

struct ImageNodeView: View {
    let source: String
    let label: String
    let size: Widget.ImageSize
    @State private var loaded: LoadedImage?

    var body: some View {
        frame
            .overlay {
                if let loaded, loaded.source == source {
                    Image(decorative: loaded.image, scale: 1)
                        .resizable()
                        .scaledToFill()
                }
            }
            .background(.quaternary)
            .clipShape(.rect(cornerRadius: 8))
            // What is cropped would still react to touches.
            .contentShape(.rect)
            .accessibilityElement()
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isImage)
            .accessibilityHidden(label.isEmpty)
            // Tries again when the image comes back on screen.
            .task(id: source) {
                guard loaded?.source != source else { return }
                loaded = await ImageLoader.shared.image(source)
            }
    }

    @ViewBuilder
    private var frame: some View {
        switch size {
        case .small: Color.clear.frame(width: 48, height: 48)
        case .medium: Color.clear.frame(width: 96, height: 96)
        case .wide(let width, let height):
            Color.clear.aspectRatio(CGFloat(width) / CGFloat(height), contentMode: .fit)
        }
    }
}

final class LoadedImage: Sendable {
    let source: String
    let image: CGImage

    init(source: String, image: CGImage) {
        self.source = source
        self.image = image
    }
}

/// Loads images outside of the main thread, and keeps some of them.
actor ImageLoader {
    static let shared = ImageLoader()

    /// No screen needs more, and a large photo would take a lot of memory.
    private static let maxPixels = 2048

    private let cache = NSCache<NSString, LoadedImage>()

    init() {
        cache.totalCostLimit = 64 * 1024 * 1024
    }

    /// Nil if the image can't be loaded.
    func image(_ source: String) async -> LoadedImage? {
        if let image = cache.object(forKey: source as NSString) { return image }
        guard let data = await Self.data(source), let image = Self.decode(data) else { return nil }
        let loaded = LoadedImage(source: source, image: image)
        cache.setObject(
            loaded, forKey: source as NSString, cost: image.bytesPerRow * image.height)
        return loaded
    }

    private static func data(_ source: String) async -> Data? {
        if source.hasPrefix("data:") {
            // A part of the app, which Rust sends as base64.
            guard let comma = source.firstIndex(of: ",") else { return nil }
            return Data(base64Encoded: String(source[source.index(after: comma)...]))
        }
        guard let url = URL(string: source) else { return nil }
        // Such as a photo that the user picked.
        if url.isFileURL { return try? Data(contentsOf: url) }
        guard let (data, response) = try? await URLSession.shared.data(from: url),
            let status = (response as? HTTPURLResponse)?.statusCode, 200..<300 ~= status
        else { return nil }
        return data
    }

    private static func decode(_ data: Data) -> CGImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixels,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}
