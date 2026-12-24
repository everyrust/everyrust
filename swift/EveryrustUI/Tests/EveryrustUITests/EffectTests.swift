import Foundation
import Testing

@testable import EveryrustUI

/// Results that the Rust test in `everyrust_ui/tests/contract.rs` reads.
private let results: [EffectResult] = [
    .response(status: 200, headers: [.init(name: "x-reply", value: "ok")], body: Data([0, 255])),
    .value(Data([0, 255])),
    .value(nil),
    .value(Data()),
    .value(Data([0, 255])),
    .keys(["n2", "other", "n1"]),
    .failed(reason: .io, message: "disk full"),
    .failed(reason: .timeout, message: ""),
    .now(date: .init(year: 2026, month: 12, day: 24), time: .init(hour: 14, minute: 30)),
    .value(nil),
    .value(Data([0, 255])),
    .failed(reason: .io, message: "locked"),
    .rows([
        SQLRows(
            columns: ["?", "?", "?", "?", "?"],
            rows: [[.integer(.max), .real(5), .text("ཀ"), .blob(Data([0, 255])), .null]])
    ]),
    .failed(reason: .constraint, message: "NOT NULL"),
    .message(pressed: false),
    .message(pressed: false),
    .message(pressed: true),
]

@MainActor
struct EffectProtocolTests {
    private final class EffectTransport: Transport {
        var responses: [Data] = []
        func start() -> Data { fixture("effects") }
        func dispatch(_ event: Data) -> Data { fatalError("not used") }
        func resolve(_ response: Data) -> Data {
            responses.append(response)
            return Data(#"{"patches":[],"effects":[],"error":null}"#.utf8)
        }
    }

    private final class FakeEffects: EffectRunner {
        var effects: [Effect] = []
        func run(_ effect: Effect, done: @escaping @MainActor @Sendable (EffectResult) -> Void) {
            effects.append(effect)
            done(results[effects.count - 1])
        }
    }

    @Test func effectsAndResultsMatchTheFixtures() throws {
        let transport = EffectTransport()
        let fake = FakeEffects()
        let engine = Engine(transport: transport, effects: fake)

        // Each one gives way to the next one.
        let deleted = ShortMessage(id: 17, text: "Note deleted", action: "Undo")
        let copied = ShortMessage(id: 16, text: "Copied", action: nil)
        #expect(engine.message == deleted)
        engine.close(copied, pressed: true)
        #expect(engine.message == deleted)
        engine.close(deleted, pressed: true)
        #expect(engine.message == nil)

        #expect(engine.failure == nil)
        #expect(
            fake.effects == [
                .http(
                    HTTPRequest(
                        method: "POST", url: "https://example.com/notes?q=1",
                        headers: [
                            .init(name: "x-test", value: "yes"),
                            .init(name: "content-type", value: "application/octet-stream"),
                        ],
                        body: Data([0, 255]))),
                .storageRead(key: "a"),
                .storageWrite(key: "a", value: Data([0, 255])),
                .storageDelete(key: "a"),
                .storageRead(key: "a"),
                .storageKeys,
                .storageRead(key: "b"),
                .http(
                    HTTPRequest(
                        method: "GET", url: "https://example.com/", headers: [], body: Data())),
                .now,
                .secureWrite(key: "token", value: Data([0, 255])),
                .secureRead(key: "token"),
                .secureDelete(key: "token"),
                .database(
                    name: "shop", migrations: ["CREATE TABLE tea (id INTEGER PRIMARY KEY)"],
                    statements: [
                        SQLStatement(
                            sql: "SELECT ?, ?, ?, ?, ?",
                            params: [
                                .integer(.max), .real(5), .text("ཀ"), .blob(Data([0, 255])), .null,
                            ])
                    ]),
                .database(
                    name: "shop", migrations: ["CREATE TABLE tea (id INTEGER PRIMARY KEY)"],
                    statements: [
                        SQLStatement(sql: "DELETE FROM tea", params: []),
                        SQLStatement(sql: "INSERT INTO tea VALUES (?)", params: [.integer(1)]),
                    ]),
            ])
        let actual = try transport.responses.map { try JSONSerialization.jsonObject(with: $0) }
        let expected = try JSONSerialization.jsonObject(with: fixture("results")) as! NSArray
        #expect(actual as NSArray == expected)
    }
}

@MainActor
struct SecureStorageTests {
    /// Also the name in the Keychain, so that tests don't see the values of others.
    private let name = "everyrust-test-\(UUID())"

    private func effects(directory: String) -> NativeEffects {
        NativeEffects(
            configuration: .ephemeral,
            directory: .temporaryDirectory.appending(path: name).appending(path: directory),
            keychainService: name)
    }

    @Test func keepsSecretsUntilTheAppIsInstalledAgain() async {
        defer {
            try? FileManager.default.removeItem(at: .temporaryDirectory.appending(path: name))
        }
        let first = effects(directory: "first")
        #expect(await first.result(.secureRead(key: "token")) == .value(nil))
        #expect(await first.result(.secureDelete(key: "token")) == .value(nil))
        for value in [Data([1]), Data([0, 255])] {
            #expect(await first.result(.secureWrite(key: "token", value: value)) == .value(nil))
        }
        _ = await first.result(.secureWrite(key: "other", value: Data([2])))

        // As after a restart.
        let restarted = effects(directory: "first")
        #expect(await restarted.result(.secureRead(key: "token")) == .value(Data([0, 255])))
        #expect(await restarted.result(.secureRead(key: "Token")) == .value(nil))
        // It is not with the other values.
        #expect(await restarted.result(.storageKeys) == .keys([]))
        #expect(await restarted.result(.secureDelete(key: "token")) == .value(nil))
        #expect(await restarted.result(.secureRead(key: "token")) == .value(nil))

        // The files are gone after a new installation, but the Keychain is not.
        let installed = effects(directory: "second")
        #expect(await installed.result(.secureRead(key: "other")) == .value(nil))
    }
}

@MainActor
struct StorageTests {
    private let directory = FileManager.default.temporaryDirectory
        .appending(path: "everyrust-\(UUID())")

    private func effects() -> NativeEffects {
        NativeEffects(
            configuration: .ephemeral, directory: directory, keychainService: "not used")
    }

    @Test func keepsValuesUnderAnyKey() async {
        defer { try? FileManager.default.removeItem(at: directory) }
        let first = effects()
        #expect(await first.result(.storageRead(key: "a")) == .value(nil))
        #expect(await first.result(.storageKeys) == .keys([]))

        let keys = ["a", "A", "", "../up", "a/b.c%20", "ཀ་ཁ", "é", "e\u{301}"]
        for key in keys {
            let write = Effect.storageWrite(key: key, value: Data(key.utf8))
            #expect(await first.result(write) == .value(nil), "\(key)")
        }

        // As after a restart.
        let second = effects()
        for key in keys {
            #expect(await second.result(.storageRead(key: key)) == .value(Data(key.utf8)))
        }
        guard case .keys(let stored) = await second.result(.storageKeys) else {
            Issue.record("no keys")
            return
        }
        #expect(Set(stored.map { Array($0.utf8) }) == Set(keys.map { Array($0.utf8) }))
        #expect(await second.result(.storageDelete(key: "a")) == .value(Data("a".utf8)))
        #expect(await second.result(.storageDelete(key: "a")) == .value(nil))
        #expect(await second.result(.storageRead(key: "A")) == .value(Data("A".utf8)))
    }

    @Test func aLaterWriteWins() async {
        defer { try? FileManager.default.removeItem(at: directory) }
        let effects = effects()
        for n in 0..<200 {
            effects.run(.storageWrite(key: "n", value: Data("\(n)".utf8))) { _ in }
        }
        #expect(await effects.result(.storageRead(key: "n")) == .value(Data("199".utf8)))
    }

    @Test func aWriteThatFailsIsReported() async {
        let key = String(repeating: "k", count: 300)
        let result = await effects().result(.storageWrite(key: key, value: Data()))
        guard case .failed(.io, _) = result else {
            Issue.record("\(result)")
            return
        }
        try? FileManager.default.removeItem(at: directory)
    }
}

@MainActor
struct DatabaseTests {
    private let directory = FileManager.default.temporaryDirectory
        .appending(path: "everyrust-\(UUID())")
    private let tables = [
        "CREATE TABLE tea (id TEXT PRIMARY KEY, stock INTEGER CHECK (stock >= 0))",
        "CREATE TABLE bill (tea TEXT REFERENCES tea (id))",
    ]

    private func effects() -> NativeEffects {
        NativeEffects(
            configuration: .ephemeral, directory: directory, keychainService: "not used")
    }

    private func run(
        _ effects: NativeEffects, _ statements: [(String, [SQLValue])], migrations: [String]? = nil
    ) async -> EffectResult {
        await effects.result(
            .database(
                name: "shop", migrations: migrations ?? tables,
                statements: statements.map { SQLStatement(sql: $0.0, params: $0.1) }))
    }

    private func reason(_ result: EffectResult) -> EffectResult.FailureReason? {
        if case .failed(let reason, _) = result { reason } else { nil }
    }

    @Test func keepsEveryKindOfValue() async {
        defer { try? FileManager.default.removeItem(at: directory) }
        let values: [SQLValue] = [
            .integer(.min), .integer(.max), .real(0.1), .real(5), .text("ཀ\0 'x'"), .text(""),
            .blob(Data([0, 255])), .blob(Data()), .null,
        ]
        let marks = values.map { _ in "?" }.joined(separator: ",")
        let columns = values.indices.map { "c\($0)" }
        let table = ["CREATE TABLE a (\(columns.joined(separator: ",")))"]
        let insert = ("INSERT INTO a VALUES (\(marks))", values)
        #expect(
            await run(effects(), [insert, insert], migrations: table)
                == .rows([SQLRows(changed: 1), SQLRows(changed: 1)]))
        // As after a restart.
        #expect(
            await run(effects(), [("SELECT * FROM a", []), ("DELETE FROM a", [])], migrations: table)
                == .rows([SQLRows(columns: columns, rows: [values, values]), SQLRows(changed: 2)]))
    }

    @Test func doesAllOrNothing() async {
        defer { try? FileManager.default.removeItem(at: directory) }
        let effects = effects()
        _ = await run(effects, [("INSERT INTO tea VALUES ('t', 1)", [])])
        let sell: [(String, [SQLValue])] = [
            ("INSERT INTO bill VALUES (?)", [.text("t")]),
            ("UPDATE tea SET stock = stock - 1", []),
        ]
        #expect(await run(effects, sell) == .rows([SQLRows(changed: 1), SQLRows(changed: 1)]))
        #expect(await reason(run(effects, sell)) == .constraint)
        let count = SQLRows(columns: ["n"], rows: [[.integer(1)]])
        #expect(await run(effects, [("SELECT count(*) AS n FROM bill", [])]) == .rows([count]))
        #expect(await reason(run(effects, [("INSERT INTO bill VALUES ('x')", [])])) == .constraint)
        // Mistakes in the SQL.
        #expect(await reason(run(effects, [("SELEC 1", [])])) == .io)
        #expect(await reason(run(effects, [("SELECT ?, ?", [.null])])) == .io)
        #expect(await reason(run(effects, [("SELECT ?", [.null, .null])])) == .io)
        #expect(await reason(run(effects, [("SELECT 9e999", [])])) == .io)
        #expect(await run(effects, [("SELECT count(*) AS n FROM bill", [])]) == .rows([count]))
    }

    @Test func doesOnlyNewMigrations() async {
        defer { try? FileManager.default.removeItem(at: directory) }
        let first = effects()
        _ = await run(
            first, [("INSERT INTO tea VALUES ('t', 1)", []), ("INSERT INTO bill VALUES ('t')", [])])

        // It would leave a bill without its tea, so nothing changes.
        let broken = tables + ["CREATE TABLE x (y)", "DELETE FROM tea"]
        #expect(await reason(run(first, [], migrations: broken)) == .constraint)

        let next =
            tables + [
                "CREATE TABLE new_tea (id TEXT PRIMARY KEY, name TEXT)",
                "INSERT INTO new_tea SELECT id, 'old' FROM tea", "DROP TABLE tea",
                "ALTER TABLE new_tea RENAME TO tea",
            ]
        let name = [("SELECT name FROM tea JOIN bill ON tea = id", [SQLValue]())]
        let old = EffectResult.rows([SQLRows(columns: ["name"], rows: [[.text("old")]])])
        // The first one is still open, as when only the code of the app is replaced.
        #expect(await run(first, name, migrations: next) == old)
        #expect(await run(effects(), name, migrations: next) == old)
        // Foreign keys are on again.
        let bill = [("INSERT INTO bill VALUES ('x')", [SQLValue]())]
        #expect(await reason(run(first, bill, migrations: next)) == .constraint)
        // An older version of the app.
        #expect(await reason(run(effects(), [])) == .io)
    }

    @Test func aFileThatIsNotADatabaseIsReported() async throws {
        defer { try? FileManager.default.removeItem(at: directory) }
        let folder = directory.appending(path: "databases")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let text = Data(String(repeating: "not a database ", count: 100).utf8)
        try text.write(to: folder.appending(path: "shop.sqlite"))
        #expect(await reason(run(effects(), [])) == .io)
    }
}

@MainActor
@Suite(.serialized)
struct HTTPTests {
    /// Answers without a network.
    private final class Server: URLProtocol {
        nonisolated(unsafe) static var error: URLError.Code?

        override class func canInit(with request: URLRequest) -> Bool { true }
        override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
        override func stopLoading() {}
        override func startLoading() {
            if let code = Self.error {
                client?.urlProtocol(self, didFailWithError: URLError(code))
                return
            }
            var body = Data()
            if let stream = request.httpBodyStream {
                stream.open()
                var buffer = [UInt8](repeating: 0, count: 100)
                while case let count = stream.read(&buffer, maxLength: 100), count > 0 {
                    body.append(contentsOf: buffer[..<count])
                }
            }
            let response = HTTPURLResponse(
                url: request.url!, statusCode: 404, httpVersion: nil,
                headerFields: [
                    "x-method": request.httpMethod!,
                    "x-echo": request.value(forHTTPHeaderField: "x-test") ?? "",
                ])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: body)
            client?.urlProtocolDidFinishLoading(self)
        }
    }

    private func send(_ method: String, _ url: String, body: Data = Data()) async -> EffectResult {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Server.self]
        let effects = NativeEffects(
            configuration: configuration, directory: .temporaryDirectory,
            keychainService: "not used")
        return await effects.result(
            .http(
                HTTPRequest(
                    method: method, url: url, headers: [.init(name: "x-test", value: "yes")],
                    body: body)))
    }

    @Test func sendsTheRequestAndGivesAnyStatus() async {
        Server.error = nil
        let result = await send("PATCH", "https://example.com/", body: Data([0, 255]))
        guard case .response(404, let headers, Data([0, 255])) = result else {
            Issue.record("\(result)")
            return
        }
        #expect(headers.contains(.init(name: "x-method", value: "PATCH")))
        #expect(headers.contains(.init(name: "x-echo", value: "yes")))
    }

    @Test func saysWhyARequestFailed() async {
        for (code, expected) in [
            (URLError.timedOut, EffectResult.FailureReason.timeout),
            (.notConnectedToInternet, .io), (.unsupportedURL, .url),
        ] {
            Server.error = code
            guard case .failed(let reason, _) = await send("GET", "https://example.com/") else {
                Issue.record("no failure for \(code)")
                continue
            }
            #expect(reason == expected)
        }
    }
}

extension NativeEffects {
    fileprivate func result(_ effect: Effect) async -> EffectResult {
        await withCheckedContinuation { continuation in
            run(effect) { continuation.resume(returning: $0) }
        }
    }
}
