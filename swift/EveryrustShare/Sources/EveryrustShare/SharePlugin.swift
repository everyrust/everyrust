import EveryrustUI
import SwiftUI
import UIKit

/// The iOS part of the crate `everyrust_share`: `EveryrustApp(plugins: [SharePlugin()])`.
public struct SharePlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_share.share", share)
        registry.call("everyrust_share.copy") { (copy: CopyText) in
            UIPasteboard.general.string = copy.text
        }
        registry.call("everyrust_share.open") { (link: OpenLink) in
            guard let url = URL(string: link.url), url.scheme != nil else { throw NotALink() }
            guard await UIApplication.shared.open(url) else { throw PluginUnavailable() }
        }
        registry.call("everyrust_share.settings") { (_: OpenSettings) in
            guard let url = URL(string: UIApplication.openSettingsURLString),
                await UIApplication.shared.open(url)
            else { throw PluginUnavailable() }
        }
        registry.view("everyrust_share.paste") {
            (_: PasteButton, send: @escaping @MainActor (String) -> Void) in
            // Apple's own button. Any other way to read the clipboard asks the user first.
            SwiftUI.PasteButton(payloadType: String.self) { texts in
                guard let text = texts.first, !text.isEmpty else { return }
                Task { @MainActor in send(text) }
            }
        }
    }

    private func share(_ share: Share) async throws {
        var items: [Any] = []
        if let text = share.text { items.append(text) }
        if let link = share.link {
            guard let url = URL(string: link) else { throw NotALink() }
            items.append(url)
        }
        guard let screen = PluginRegistry.screen else { throw PluginUnavailable() }
        let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
        // An iPad shows it as a popover, which has to come from somewhere.
        if let popover = sheet.popoverPresentationController {
            popover.sourceView = screen.view
            popover.sourceRect = CGRect(
                x: screen.view.bounds.midX, y: screen.view.bounds.midY, width: 0, height: 0)
            popover.permittedArrowDirections = []
        }
        await withCheckedContinuation { continuation in
            screen.present(sheet, animated: true) { continuation.resume() }
        }
    }
}

private struct NotALink: LocalizedError {
    var errorDescription: String? { "this is not a link" }
}

// The same fields as in Rust.

private struct Share: Decodable {
    let text: String?
    let link: String?
}

private struct CopyText: Decodable { let text: String }
private struct OpenLink: Decodable { let url: String }
private struct OpenSettings: Decodable {}
/// iOS writes the label itself.
private struct PasteButton: Decodable {}
