#if canImport(UIKit)
    import AuthenticationServices
    import EveryrustUI
    import os
    import SwiftUI
    import WebKit

    /// The iOS part of the crate `everyrust_web_view`: `EveryrustApp(plugins: [WebViewPlugin()])`.
    public struct WebViewPlugin: Plugin {
        public init() {}

        public func register(in registry: PluginRegistry) {
            registry.view("everyrust_web_view.page") {
                (page: Page, send: @escaping @MainActor (PageEvent) -> Void) in
                PageView(page: page, send: send)
                    .frame(height: CGFloat(page.height))
            }
            registry.call("everyrust_web_view.sign_in") { (signIn: SignIn) -> String? in
                try await BrowserScreen().show(signIn)
            }
        }
    }

    /// `WKWebView`, which is also what SwiftUI's `WebView` of iOS 26 shows.
    private struct PageView: UIViewRepresentable {
        let page: Page
        let send: @MainActor (PageEvent) -> Void

        func makeCoordinator() -> Coordinator { Coordinator() }

        func makeUIView(context: Context) -> WKWebView {
            let view = WKWebView(frame: .zero, configuration: WKWebViewConfiguration())
            view.navigationDelegate = context.coordinator
            // Swiping from the edge goes back, as in Safari.
            view.allowsBackForwardNavigationGestures = true
            return view
        }

        func updateUIView(_ view: WKWebView, context: Context) {
            let coordinator = context.coordinator
            coordinator.page = page
            coordinator.send = send
            // Only a new address loads, so that the user stays where they are.
            guard coordinator.opened != page.url else { return }
            coordinator.opened = page.url
            // Not `file:` or `javascript:`, which could reach more than the website.
            guard let url = URL(string: page.url), page.allows(url) else {
                Logger(subsystem: "everyrust", category: "web-view").error(
                    "A web page needs an https link, and not \(page.url, privacy: .public)")
                return
            }
            view.load(URLRequest(url: url))
        }

        static func dismantleUIView(_ view: WKWebView, coordinator: Coordinator) {
            view.stopLoading()
        }

        @MainActor
        final class Coordinator: NSObject, WKNavigationDelegate {
            var page: Page?
            var send: @MainActor (PageEvent) -> Void = { _ in }
            var opened: String?

            func webView(
                _ webView: WKWebView, decidePolicyFor action: WKNavigationAction
            ) async -> WKNavigationActionPolicy {
                // Frames inside the page, such as a video, may come from anywhere.
                let isPage = action.targetFrame?.isMainFrame ?? true
                guard isPage, let url = action.request.url else { return .allow }
                guard page?.allows(url) == true else {
                    send(PageEvent(kind: "blocked", url: url.absoluteString))
                    return .cancel
                }
                // A link to a new window opens here, because there are no windows.
                if action.targetFrame == nil {
                    webView.load(action.request)
                    return .cancel
                }
                return .allow
            }

            func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
                send(
                    PageEvent(
                        kind: "loaded", url: webView.url?.absoluteString ?? page?.url ?? "",
                        title: webView.title ?? ""))
            }

            func webView(
                _ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error
            ) {
                failed(webView, error)
            }

            func webView(
                _ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                withError error: any Error
            ) {
                failed(webView, error)
            }

            private func failed(_ webView: WKWebView, _ error: any Error) {
                let error = error as NSError
                // Another page started, or this one was blocked above.
                let isStopped =
                    (error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled)
                    || (error.domain == "WebKitErrorDomain" && error.code == 102)
                guard !isStopped else { return }
                let url = error.userInfo[NSURLErrorFailingURLStringErrorKey] as? String
                send(
                    PageEvent(
                        kind: "failed", url: url ?? webView.url?.absoluteString ?? "",
                        message: error.localizedDescription))
            }
        }
    }

    /// Apple's sheet with Safari for signing in. It closes when the website opens the scheme.
    @MainActor
    private final class BrowserScreen: NSObject, ASWebAuthenticationPresentationContextProviding {
        private var window: UIWindow?
        /// The session keeps neither itself nor this alive.
        private var session: ASWebAuthenticationSession?

        /// The answer is `nil` if the user closes it.
        func show(_ signIn: SignIn) async throws -> String? {
            guard let url = URL(string: signIn.url), url.scheme != nil else { throw NotALink() }
            guard let window = PluginRegistry.screen?.viewIfLoaded?.window else {
                throw PluginUnavailable()
            }
            self.window = window
            defer { session = nil }
            return try await withCheckedThrowingContinuation { continuation in
                // Only one answer, also if iOS both refuses to start and calls back.
                let waiting = OSAllocatedUnfairLock<CheckedContinuation<String?, any Error>?>(
                    initialState: continuation)
                let session = ASWebAuthenticationSession(
                    url: url, callback: .customScheme(signIn.callback_scheme)
                ) { callback, error in
                    let result: Result<String?, any Error> =
                        if let callback {
                            .success(callback.absoluteString)
                        } else if let error = error as? ASWebAuthenticationSessionError,
                            error.code == .canceledLogin
                        {
                            .success(nil)
                        } else {
                            .failure(error ?? PluginUnavailable())
                        }
                    waiting.withLock { $0.take() }?.resume(with: result)
                }
                session.presentationContextProvider = self
                session.prefersEphemeralWebBrowserSession = signIn.ephemeral
                self.session = session
                if !session.start() {
                    waiting.withLock { $0.take() }?.resume(throwing: PluginUnavailable())
                }
            }
        }

        func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
            window ?? ASPresentationAnchor()
        }
    }

    private struct NotALink: LocalizedError {
        var errorDescription: String? { "this is not a link" }
    }

    // The same names as in Rust.

    private struct Page: Decodable {
        let url: String
        let label: String
        let hosts: [String]
        let height: UInt16

        /// The same as `WebPage::allows` in Rust.
        func allows(_ url: URL) -> Bool {
            guard let scheme = url.scheme?.lowercased(), scheme == "https" || scheme == "http",
                let host = url.host()?.lowercased()
            else { return false }
            return hosts.contains { host == $0 || host.hasSuffix("." + $0) }
        }
    }

    private struct PageEvent: Encodable {
        let kind: String
        let url: String
        var title: String?
        var message: String?
    }

    private struct SignIn: Decodable {
        let url: String
        let callback_scheme: String
        let ephemeral: Bool
    }
#endif
