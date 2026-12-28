import OSLog
import SwiftUI

/// The Swift part of a library that adds native work or native views. The app gives it to
/// `EveryrustApp(plugins:)`.
@MainActor
public protocol Plugin {
    /// Say what the plugin can do, under the names that its Rust part uses.
    func register(in registry: PluginRegistry)
}

/// Throw this if the device can't do what the app asks for.
public struct PluginUnavailable: Error {
    public init() {}
}

/// Throw this if the user did not allow it, now or before.
public struct PluginDenied: Error {
    public init() {}
}

/// What the plugins of an app can do.
@MainActor
public final class PluginRegistry {
    private typealias Call = @MainActor (Data) async throws -> Data
    typealias Send = @MainActor (String) -> Void
    private typealias MakeView = @MainActor (Data, @escaping Send) throws -> AnyView

    private var calls: [String: Call] = [:]
    private var views: [String: MakeView] = [:]
    private let log = Logger(subsystem: "everyrust", category: "plugin")
    /// The engine hears of the links here.
    var onOpen: (URL) -> Void = { _ in }
    /// And of the work in the background.
    var onBackground: (String) -> Bool = { _ in false }
    var onBackgroundEnded: (String) -> Void = { _ in }
    /// `EveryrustApp.prepare(plugins:)` in `EveryrustHost` sets it.
    package static var starter: (@MainActor () -> PluginRegistry)?

    init(_ plugins: [any Plugin]) {
        for plugin in plugins { plugin.register(in: self) }
    }

    /// Does the work of the Rust type with this `NAME`, and returns the answer.
    public func call<Input: Decodable, Output: Encodable>(
        _ name: String, _ run: @escaping @MainActor (Input) async throws -> Output
    ) {
        calls[name] = { try await JSONEncoder().encode(run(JSONDecoder().decode(Input.self, from: $0))) }
    }

    /// The same for an `Output` of `()` in Rust.
    public func call<Input: Decodable>(
        _ name: String, _ run: @escaping @MainActor (Input) async throws -> Void
    ) {
        calls[name] = {
            try await run(JSONDecoder().decode(Input.self, from: $0))
            return Data("null".utf8)
        }
    }

    /// Draws the Rust type with this `NAME`. The view calls the second parameter when the user
    /// does something.
    public func view<Input: Decodable, Event: Encodable, Content: View>(
        _ name: String,
        @ViewBuilder _ content:
            @escaping @MainActor (Input, @escaping @MainActor (Event) -> Void) -> Content
    ) {
        views[name] = { [log] input, send in
            let input = try JSONDecoder().decode(Input.self, from: input)
            return AnyView(
                content(input) { event in
                    do {
                        send(String(decoding: try JSONEncoder().encode(event), as: UTF8.self))
                    } catch {
                        log.error("The event of \(name) can't be sent: \(error)")
                    }
                })
        }
    }

    /// Gives the app a link, as if the user opened it. This is for something of the plugin that the
    /// user tapped outside the app, such as a notification.
    public func open(_ link: URL) { onOpen(link) }

    /// Tells the app that the system gives it time now for its work in the background with this
    /// name. The app gets the `background` event of `export_app!`. Gives false if the app can't
    /// take it, for example because it has no such event.
    public func background(_ name: String) -> Bool { onBackground(name) }

    /// Tells the app that the time for its work in the background with this name is over. The app
    /// gets the `background` event of `export_app!` again, so that it can stop the work.
    public func backgroundEnded(_ name: String) { onBackgroundEnded(name) }

    /// Starts the Rust app without its UI if it is not running yet, and gives its plugins. This is
    /// for a plugin that the system wakes, such as for work in the background. Gives nil if the app
    /// did not call `EveryrustApp.prepare(plugins:)`.
    public static func start() -> PluginRegistry? { starter?() }

    func run(_ name: String, _ input: String) async -> EffectResult {
        guard let call = calls[name] else {
            log.error("No plugin does \(name). Add it to EveryrustApp(plugins:)")
            return .failed(reason: .unavailable, message: "")
        }
        do {
            let output = try await call(Data(input.utf8))
            return .plugin(output: String(decoding: output, as: UTF8.self))
        } catch is PluginUnavailable {
            return .failed(reason: .unavailable, message: "")
        } catch is PluginDenied {
            return .failed(reason: .denied, message: "")
        } catch {
            return .failed(reason: .io, message: error.localizedDescription)
        }
    }

    func view(_ name: String, _ input: String, send: @escaping Send) -> AnyView {
        guard let make = views[name] else {
            log.error("No plugin draws \(name). Add it to EveryrustApp(plugins:)")
            return AnyView(Text("No plugin draws \(name)"))
        }
        do {
            return try make(Data(input.utf8), send)
        } catch {
            log.error("\(name) can't be drawn: \(error)")
            return AnyView(Text("\(name) can't be drawn"))
        }
    }
}
