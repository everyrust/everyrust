import SwiftUI

/// A text that goes away by itself.
struct ShortMessage: Hashable {
    let id: UInt64
    let text: String
    /// The label of its button.
    let action: String?

    /// As long as Material shows it on Android.
    var duration: Duration { action == nil ? .seconds(4) : .seconds(10) }
}

/// Apple has no control for a short message. If the app has tabs, it is in the bar above them,
/// which is there from iOS 26.1. Without that bar, the user feels it and a screen reader says
/// it.
struct MessageModifier: ViewModifier {
    let engine: Engine

    func body(content: Content) -> some View {
        content
            .sensoryFeedback(.success, trigger: engine.message) { _, message in
                message != nil && !engine.hasMessageBar
            }
            .task(id: engine.message) {
                guard let message = engine.message else { return }
                message.announce()
                try? await Task.sleep(for: message.duration)
                guard !Task.isCancelled else { return }
                engine.close(message, pressed: false)
            }
    }
}

extension ShortMessage {
    @MainActor
    fileprivate func announce() {
        var words = AttributedString(text)
        // Otherwise the name of the button that the user pressed cuts it off.
        words.accessibilitySpeechAnnouncementPriority = .high
        AccessibilityNotification.Announcement(words).post()
    }
}

extension Engine {
    /// A sheet is in front of the bar.
    fileprivate var hasMessageBar: Bool {
        #if os(iOS)
            if #available(iOS 26.1, *), case .tabs = root?.widget { return !hasSheet }
        #endif
        return false
    }
}

extension View {
    /// Shows the short message above the tabs of this `TabView`.
    @ViewBuilder
    func messageBar(of engine: Engine) -> some View {
        #if os(iOS)
            if #available(iOS 26.1, *) {
                modifier(MessageBar(engine: engine))
            } else {
                self
            }
        #else
            self
        #endif
    }
}

#if os(iOS)
    @available(iOS 26.1, *)
    private struct MessageBar: ViewModifier {
        let engine: Engine
        /// Still drawn while the bar goes away.
        @State private var last: ShortMessage?

        func body(content: Content) -> some View {
            content
                .tabViewBottomAccessory(isEnabled: engine.message != nil) {
                    if let message = engine.message ?? last {
                        HStack {
                            Text(message.text)
                                .lineLimit(2)
                                .minimumScaleFactor(0.8)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            if let action = message.action {
                                Button(action) { engine.close(message, pressed: true) }
                            }
                        }
                        .padding(.horizontal)
                    }
                }
                .onChange(of: engine.message) { _, message in
                    if let message { last = message }
                }
        }
    }
#endif
