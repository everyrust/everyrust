import Foundation
import SwiftUI
import Testing

@testable import EveryrustUI

private struct TestPlugin: Plugin {
    struct Double: Decodable { let number: Int }
    struct Dial: Decodable { let label: String }
    struct TooSmall: LocalizedError { var errorDescription: String? { "too small" } }

    func register(in registry: PluginRegistry) {
        registry.call("test.double") { (input: Double) -> Int in
            switch input.number {
            case 1: throw PluginUnavailable()
            case 2: throw TooSmall()
            case 3: throw PluginDenied()
            default: input.number * 2
            }
        }
        registry.call("test.nothing") { (_: Double) in }
        registry.view("test.dial") { (dial: Dial, send: @escaping @MainActor (Int) -> Void) in
            Button(dial.label) { send(7) }
        }
    }
}

@MainActor
struct PluginTests {
    private final class PluginTransport: Transport {
        var events: [Data] = []
        var responses: [Data] = []
        func start() -> Data { fixture("plugin") }
        func dispatch(_ event: Data) -> Data {
            events.append(event)
            return Data(#"{"patches":[],"effects":[],"error":null}"#.utf8)
        }
        func resolve(_ response: Data) -> Data {
            responses.append(response)
            return Data(#"{"patches":[],"effects":[],"error":null}"#.utf8)
        }
    }

    @Test func callsAndEventsMatchTheFixtures() async throws {
        let transport = PluginTransport()
        let engine = Engine(transport: transport, plugins: [TestPlugin()])
        while transport.responses.count < 5 { await Task.yield() }
        #expect(engine.failure == nil)

        let dial = try #require(engine.root?.children.first)
        #expect(dial.widget == .plugin(name: "test.dial", input: #"{"label":"Volume"}"#))
        engine.send(dial, .plugin(output: "7"))

        let read = { (data: Data) in try JSONSerialization.jsonObject(with: data) as! NSDictionary }
        let expected = try read(fixture("pluginReplies"))
        let results = try transport.responses.map(read).sorted {
            ($0["id"] as! Int) < ($1["id"] as! Int)
        }
        #expect(Array(results.prefix(4)) as NSArray == expected["results"] as? NSArray)
        #expect(try read(transport.events[0]) == expected["event"] as? NSDictionary)
    }

    @Test func nothingIsNullAndAMissingPluginIsUnavailable() async {
        let registry = PluginRegistry([TestPlugin()])
        #expect(await registry.run("test.nothing", #"{"number":1}"#) == .plugin(output: "null"))
        let missing = await registry.run("test.other", "{}")
        #expect(missing == .failed(reason: .unavailable, message: ""))
    }
}
