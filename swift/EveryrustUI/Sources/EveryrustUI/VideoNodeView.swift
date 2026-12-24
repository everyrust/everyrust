import AVKit
import SwiftUI

/// The system's player, with its own buttons, full screen and picture in picture.
struct VideoNodeView: View {
    let url: String
    let label: String
    @State private var player = AVPlayer()

    var body: some View {
        PlayerView(player: player)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
            .onChange(of: url, initial: true) {
                player.replaceCurrentItem(with: URL(string: url).map { AVPlayerItem(url: $0) })
            }
    }
}

#if os(iOS)
    private struct PlayerView: UIViewControllerRepresentable {
        let player: AVPlayer

        func makeUIViewController(context: Context) -> AVPlayerViewController {
            // A video has sound even if the iPhone is set to silent, as in other apps. It
            // stops the music of another app only when it plays.
            try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
            let controller = AVPlayerViewController()
            controller.player = player
            return controller
        }

        func updateUIViewController(_ controller: AVPlayerViewController, context: Context) {}

        static func dismantleUIViewController(
            _ controller: AVPlayerViewController, coordinator: ()
        ) {
            controller.player?.pause()
        }
    }
#else
    private struct PlayerView: View {
        let player: AVPlayer

        var body: some View {
            VideoPlayer(player: player).onDisappear { player.pause() }
        }
    }
#endif
