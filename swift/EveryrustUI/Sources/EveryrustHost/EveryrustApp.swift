import EveryrustFFI
import EveryrustUI
import Foundation
import SwiftUI

// Rust has one instance of the app in each process, so there is one engine too. A
// second one would take the UI and the effects away from the first.
@MainActor private let engine = Engine(transport: transport())

/// The Rust code in the app, or in a debug build that of `everyrust dev`, if it is there.
@MainActor private func transport() -> any Transport {
    let own = RustTransport()
    #if DEBUG
        if let dev = DevTransport(name: own.name, own: own) { return dev }
    #endif
    return own
}

/// The whole UI of the Rust app that is linked into this process.
public struct EveryrustApp: View {
    public init() {}

    public var body: some View {
        EngineView(engine: engine)
    }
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
