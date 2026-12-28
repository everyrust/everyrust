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

    /// Starts the Rust app as soon as iOS has launched the process, also when it gets no window,
    /// such as for work in the background. Call it in the `init` of your `App`, with the same
    /// plugins as `EveryrustApp(plugins:)`, which then shows this app.
    public static func start(plugins: [any Plugin] = []) {
        early = plugins
        // Right after the launch, which some plugins want to see first.
        Task { if let early { _ = startEngine(early) } }
    }

    private func start() -> Engine { startEngine(plugins) }
}

/// The plugins of `EveryrustApp.start`.
@MainActor private var early: [any Plugin]?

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
