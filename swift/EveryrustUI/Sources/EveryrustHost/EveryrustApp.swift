import EveryrustFFI
import EveryrustUI
import Foundation
import SwiftUI

/// The whole UI of the Rust app that is linked into this process.
public struct EveryrustApp: View {
    @State private var engine = Engine(transport: RustTransport())

    public init() {}

    public var body: some View {
        EngineView(engine: engine)
    }
}

struct RustTransport: Transport {
    func start() -> Data {
        take(everyrust_start())
    }

    func dispatch(_ event: Data) -> Data {
        event.withUnsafeBytes { buffer in
            take(everyrust_dispatch(buffer.bindMemory(to: UInt8.self).baseAddress, buffer.count))
        }
    }

    private func take(_ bytes: EveryrustBytes) -> Data {
        defer { everyrust_free(bytes) }
        return Data(bytes: bytes.data, count: bytes.len)
    }
}
