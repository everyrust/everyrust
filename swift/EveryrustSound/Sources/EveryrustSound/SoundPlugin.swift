import AVFoundation
import AVKit
import EveryrustUI
import SwiftUI

/// The iOS part of the crate `everyrust_sound`: `EveryrustApp(plugins: [SoundPlugin()])`.
///
/// Recording needs `NSMicrophoneUsageDescription` in `Info.plist`.
public struct SoundPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        // Those of the last time, unless it records now.
        Recorder.clean()
        registry.call("everyrust_sound.play") { (sound: PlaySound) in
            try await Effect().play(sound)
        }
        registry.call("everyrust_sound.record") { (_: RecordSound) in
            try await Recorder.start()
        }
        registry.call("everyrust_sound.stop") { (_: StopRecording) -> Recording? in
            Recorder.stop()
        }
        registry.call("everyrust_sound.read") { (recording: ReadRecording) -> Data in
            try await Recorder.read(recording.url)
        }
        // The player sends nothing.
        registry.view("everyrust_sound.player") {
            (player: SoundPlayer, _: @escaping @MainActor (String) -> Void) in
            SoundPlayerView(sound: player)
        }
    }
}

/// The system's player, with its own buttons. iOS has no player only for sound, and this is the
/// one that the Files app shows for a sound too.
private struct SoundPlayerView: View {
    let sound: SoundPlayer
    @State private var player = AVPlayer()

    var body: some View {
        PlayerController(player: player)
            // Enough for the buttons of the player, without a picture.
            .aspectRatio(2, contentMode: .fit)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(sound.title)
            .onChange(of: sound.url, initial: true) {
                let item = URL(string: sound.url).map { AVPlayerItem(url: $0) }
                player.replaceCurrentItem(with: item)
            }
    }
}

private struct PlayerController: UIViewControllerRepresentable {
    let player: AVPlayer

    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let session = AVAudioSession.sharedInstance()
        // It plays even if the iPhone is set to silent, as in other apps, and stops the music of
        // another app only when it plays. A recording keeps its own.
        if session.category != .playAndRecord {
            try? session.setCategory(.playback, mode: .default)
        }
        let controller = AVPlayerViewController()
        controller.player = player
        return controller
    }

    func updateUIViewController(_ controller: AVPlayerViewController, context: Context) {}

    static func dismantleUIViewController(_ controller: AVPlayerViewController, coordinator: ()) {
        controller.player?.pause()
    }
}

/// The audio session of the app while short sounds play. They play along with the music of other
/// apps, and are quiet when the iPhone is set to silent, as `ambient` says.
@MainActor
private enum Ambient {
    private static var playing = 0
    /// What it was before the first sound, to give it back after the last one.
    private static var before:
        (AVAudioSession.Category, AVAudioSession.Mode, AVAudioSession.CategoryOptions)?

    static func begin() {
        playing += 1
        let session = AVAudioSession.sharedInstance()
        // A recording goes on as it is.
        guard playing == 1, session.category != .playAndRecord, session.category != .record
        else { return }
        before = (session.category, session.mode, session.categoryOptions)
        try? session.setCategory(.ambient)
    }

    static func end() {
        playing -= 1
        guard playing == 0, let before else { return }
        self.before = nil
        let session = AVAudioSession.sharedInstance()
        // Something else, such as a player, chose its own meanwhile.
        guard session.category == .ambient else { return }
        try? session.setCategory(before.0, mode: before.1, options: before.2)
    }
}

/// One short sound, until it ends.
@MainActor
private final class Effect: NSObject, AVAudioPlayerDelegate {
    private var player: AVAudioPlayer?
    private var done: CheckedContinuation<Void, any Error>?

    func play(_ sound: PlaySound) async throws {
        let player = try await Self.load(sound)
        player.delegate = self
        self.player = player
        Ambient.begin()
        defer { Ambient.end() }
        try await withCheckedThrowingContinuation { (done: CheckedContinuation<Void, any Error>) in
            self.done = done
            if !player.play() { finish(NotPlayable(text: nil)) }
        }
    }

    /// `AVAudioPlayer` plays only what is on the device, so a sound of a server comes first.
    private static func load(_ sound: PlaySound) async throws -> AVAudioPlayer {
        if let bytes = sound.bytes { return try AVAudioPlayer(data: bytes) }
        guard let text = sound.url, let url = URL(string: text) else {
            throw NotPlayable(text: "there is no sound")
        }
        if url.isFileURL { return try AVAudioPlayer(contentsOf: url) }
        let (data, response) = try await URLSession.shared.data(from: url)
        if let response = response as? HTTPURLResponse, !(200..<300).contains(response.statusCode) {
            throw NotPlayable(text: "the server answered \(response.statusCode)")
        }
        return try AVAudioPlayer(data: data)
    }

    nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        Task { @MainActor in finish(flag ? nil : NotPlayable(text: nil)) }
    }

    nonisolated func audioPlayerDecodeErrorDidOccur(_ player: AVAudioPlayer, error: (any Error)?) {
        let text = error?.localizedDescription
        Task { @MainActor in finish(NotPlayable(text: text)) }
    }

    private func finish(_ error: NotPlayable?) {
        guard let done else { return }
        self.done = nil
        player = nil
        if let error { done.resume(throwing: error) } else { done.resume() }
    }
}

/// Records from the microphone into an M4A file, until it stops. It is one for the whole app, also
/// if iOS makes the screen again.
@MainActor
private enum Recorder {
    nonisolated static let folder = FileManager.default.temporaryDirectory
        .appending(path: "everyrust_sound", directoryHint: .isDirectory)

    private static var recorder: AVAudioRecorder?
    /// The audio session before it, to give it back after.
    private static var before:
        (AVAudioSession.Category, AVAudioSession.Mode, AVAudioSession.CategoryOptions)?

    static func clean() {
        guard recorder == nil else { return }
        try? FileManager.default.removeItem(at: folder)
    }

    static func start() async throws {
        guard recorder == nil else { throw AlreadyRecording() }
        // Without this text, iOS stops the app when it asks the user.
        guard Bundle.main.object(forInfoDictionaryKey: "NSMicrophoneUsageDescription") != nil
        else { throw NoReason() }
        let session = AVAudioSession.sharedInstance()
        guard session.isInputAvailable else { throw PluginUnavailable() }
        switch AVAudioApplication.shared.recordPermission {
        case .denied: throw PluginDenied()
        case .granted: break
        // Only the first time.
        default:
            guard await AVAudioApplication.requestRecordPermission() else { throw PluginDenied() }
        }
        // Another call could have started while the user was asked.
        guard recorder == nil else { throw AlreadyRecording() }
        before = (session.category, session.mode, session.categoryOptions)
        do {
            // Sounds of the app still come from the speaker, and not from the earpiece.
            try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker])
            try session.setActive(true)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let file = folder.appending(path: "\(UUID().uuidString).m4a")
            let settings: [String: Any] = [
                AVFormatIDKey: Int(kAudioFormatMPEG4AAC),
                AVSampleRateKey: 44_100,
                AVNumberOfChannelsKey: 1,
                AVEncoderAudioQualityKey: AVAudioQuality.high.rawValue,
            ]
            let recorder = try AVAudioRecorder(url: file, settings: settings)
            guard recorder.record() else { throw NotRecording() }
            self.recorder = recorder
        } catch {
            giveBack()
            throw error
        }
    }

    static func stop() -> Recording? {
        guard let recorder else { return nil }
        self.recorder = nil
        let seconds = recorder.currentTime
        recorder.stop()
        giveBack()
        let file = recorder.url
        let size = (try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        return Recording(
            url: file.absoluteString, duration: Int((seconds * 1000).rounded()), size: size,
            type: "audio/mp4")
    }

    /// The music of other apps can play again.
    private static func giveBack() {
        let session = AVAudioSession.sharedInstance()
        try? session.setActive(false, options: .notifyOthersOnDeactivation)
        if let before { try? session.setCategory(before.0, mode: before.1, options: before.2) }
        before = nil
    }

    /// Reads one of the recordings, and no other file.
    @concurrent
    static func read(_ url: String) async throws -> Data {
        guard let name = URL(string: url)?.lastPathComponent else { throw NotReadable() }
        return try Data(contentsOf: folder.appending(path: name))
    }
}

private struct NotPlayable: LocalizedError {
    let text: String?
    var errorDescription: String? { text ?? "this sound can't be played" }
}

private struct AlreadyRecording: LocalizedError {
    var errorDescription: String? { "it records already" }
}

private struct NotRecording: LocalizedError {
    var errorDescription: String? { "the microphone can't record now" }
}

private struct NotReadable: LocalizedError {
    var errorDescription: String? { "this recording can't be read" }
}

private struct NoReason: LocalizedError {
    var errorDescription: String? {
        "Info.plist needs NSMicrophoneUsageDescription, which says what the microphone is for"
    }
}

// The same fields as in Rust.

private struct SoundPlayer: Decodable {
    let url: String
    let title: String
}

private struct PlaySound: Decodable {
    let url: String?
    /// Base64 in JSON.
    let bytes: Data?
}

private struct RecordSound: Decodable {}

private struct StopRecording: Decodable {}

private struct ReadRecording: Decodable { let url: String }

private struct Recording: Encodable, Sendable {
    let url: String
    /// In milliseconds.
    let duration: Int
    /// In bytes.
    let size: Int
    let type: String
}
