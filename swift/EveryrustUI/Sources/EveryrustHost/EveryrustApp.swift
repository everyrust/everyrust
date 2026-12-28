import EveryrustFFI
import EveryrustUI
import Foundation
import SwiftUI

// Rust has one instance of the app in each process, so there is one engine too. A
// second one would take the UI and the effects away from the first.
@MainActor private var engine: Engine?

#if DEBUG
    /// The Rust code of `everyrust run`, if it is there, or else that in the app.
    @MainActor private let transport = {
        let own = RustTransport()
        return DevTransport(name: own.name, own: own)
    }()
#else
    /// The Rust code in the app.
    @MainActor private let transport = RustTransport()
#endif

/// The whole UI of the Rust app that is linked into this process.
public struct EveryrustApp: View {
    private let plugins: [any Plugin]

    /// `plugins` are the Swift parts of the plugins that the Rust code uses.
    public init(plugins: [any Plugin] = []) {
        self.plugins = plugins
    }

    public var body: some View {
        #if DEBUG
            EngineView(engine: start()).modifier(DevConnect(transport: transport))
        #else
            EngineView(engine: start())
        #endif
    }

    /// Lets a plugin start the Rust app without a window, such as for work in the background. Call
    /// it in the `init` of your `App`, with the same plugins as `EveryrustApp(plugins:)`.
    ///
    /// Nothing starts yet. The Rust app starts when its UI opens, or when the system gives a
    /// plugin time without a window. Both use the same app, whichever comes first.
    public static func prepare(plugins: [any Plugin] = []) {
        PluginRegistry.starter = {
            if let engine { return engine.plugins }
            let new = startEngine(plugins)
            // Nobody sees it. When the UI opens, its view says that the app is on screen.
            new.change(to: .background)
            return new.plugins
        }
    }

    private func start() -> Engine { startEngine(plugins) }
}

@MainActor private func startEngine(_ plugins: [any Plugin]) -> Engine {
    if let engine { return engine }
    let new = Engine(transport: transport, plugins: plugins)
    engine = new
    return new
}

struct RustTransport: Transport {
    var name: String { String(decoding: take(everyrust_name()), as: UTF8.self) }

    func start() -> Data {
        take(everyrust_start())
    }

    func dispatch(_ event: Data) -> Data {
        call(everyrust_dispatch, event)
    }

    func resolve(_ response: Data) -> Data {
        call(everyrust_resolve, response)
    }

    private func call(
        _ function: (UnsafePointer<UInt8>?, Int) -> EveryrustBytes, _ input: Data
    ) -> Data {
        input.withUnsafeBytes { buffer in
            take(function(buffer.bindMemory(to: UInt8.self).baseAddress, buffer.count))
        }
    }

    private func take(_ bytes: EveryrustBytes) -> Data {
        defer { everyrust_free(bytes) }
        return Data(bytes: bytes.data, count: bytes.len)
    }
}
