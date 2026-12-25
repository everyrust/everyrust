import EveryrustUI
import UIKit
import UniformTypeIdentifiers

/// The iOS part of the crate `everyrust_files`: `EveryrustApp(plugins: [FilesPlugin()])`.
public struct FilesPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        // Those of the last time.
        try? FileManager.default.removeItem(at: Files.folder)
        registry.call("everyrust_files.pick", pick)
        registry.call("everyrust_files.read") { (file: ReadFile) -> Data in
            try await Files.read(file.url)
        }
        registry.call("everyrust_files.save", save)
    }

    private func pick(_ wanted: PickFiles) async throws -> [PickedFile] {
        // It runs outside of the app, and gives the app copies, also of a file in iCloud.
        let picker = UIDocumentPickerViewController(
            forOpeningContentTypes: types(wanted.types), asCopy: true)
        picker.allowsMultipleSelection = wanted.several
        return try await Files.keep(try await Picking().run(picker))
    }

    private func save(_ file: SaveFile) async throws -> Bool {
        let copy = try await Files.write(file.bytes, name: file.name)
        // The user has a copy of its own then.
        defer { try? FileManager.default.removeItem(at: copy.deletingLastPathComponent()) }
        let picker = UIDocumentPickerViewController(forExporting: [copy], asCopy: true)
        return try await !Picking().run(picker).isEmpty
    }

    /// All files if iOS doesn't know one of the types, so that the user can still pick it.
    private func types(_ wanted: [String]) -> [UTType] {
        let types = wanted.map { name -> UTType in
            switch name {
            case "image/*": .image
            case "audio/*": .audio
            case "video/*": .movie
            case "text/*": .text
            default: UTType(mimeType: name).flatMap { $0.isDeclared ? $0 : nil } ?? .item
            }
        }
        return types.isEmpty ? [.item] : types
    }
}

/// Waits until the user is done with the screen.
@MainActor
private final class Picking: NSObject, UIDocumentPickerDelegate,
    UIAdaptivePresentationControllerDelegate
{
    private var picked: [URL] = []
    private var done: CheckedContinuation<Void, Never>?

    func run(_ picker: UIDocumentPickerViewController) async throws -> [URL] {
        guard let screen = PluginRegistry.screen else { throw PluginUnavailable() }
        picker.delegate = self
        picker.presentationController?.delegate = self
        await withCheckedContinuation {
            done = $0
            screen.present(picker, animated: true)
        }
        return picked
    }

    func documentPicker(_ picker: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        finish(urls)
    }

    func documentPickerWasCancelled(_ picker: UIDocumentPickerViewController) {
        finish([])
    }

    /// The user pulled it down.
    func presentationControllerDidDismiss(_ controller: UIPresentationController) {
        finish([])
    }

    private func finish(_ urls: [URL]) {
        guard let done else { return }
        self.done = nil
        picked = urls
        done.resume()
    }
}

private enum Files {
    static let folder = FileManager.default.temporaryDirectory
        .appending(path: "everyrust_files", directoryHint: .isDirectory)

    /// Moves the copies that iOS made to a place where nothing else writes.
    @concurrent
    static func keep(_ files: [URL]) async throws -> [PickedFile] {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return try files.map { file in
            let copy = folder.appending(path: UUID().uuidString)
            try FileManager.default.moveItem(at: file, to: copy)
            let size = try copy.resourceValues(forKeys: [.fileSizeKey]).fileSize
            return PickedFile(
                url: copy.absoluteString, name: file.lastPathComponent, size: size ?? 0,
                type: UTType(filenameExtension: file.pathExtension)?.preferredMIMEType)
        }
    }

    /// Reads one of the copies, and no other file.
    @concurrent
    static func read(_ url: String) async throws -> Data {
        guard let name = URL(string: url)?.lastPathComponent else { throw NotReadable() }
        return try Data(contentsOf: folder.appending(path: name))
    }

    /// In a folder of its own, because the screen shows the name of the file.
    @concurrent
    static func write(_ bytes: Data, name: String) async throws -> URL {
        let folder = folder.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: name)
        try bytes.write(to: file)
        return file
    }
}

private struct NotReadable: LocalizedError {
    var errorDescription: String? { "this file can't be read" }
}

// The same fields as in Rust.

private struct PickFiles: Decodable {
    let several: Bool
    let types: [String]
}

private struct ReadFile: Decodable { let url: String }

private struct SaveFile: Decodable {
    let name: String
    let bytes: Data
}

private struct PickedFile: Encodable, Sendable {
    let url: String
    let name: String
    let size: Int
    let type: String?
}
