import Foundation
import Security

/// Work that the Rust app asks for.
public enum Effect: Equatable, Sendable {
    case http(HTTPRequest)
    /// The result is the value.
    case storageRead(key: String)
    /// The result is the previous value.
    case storageWrite(key: String, value: Data)
    /// The result is the previous value.
    case storageDelete(key: String)
    /// The result is all keys, in any order.
    case storageKeys
    /// The result is the value.
    case secureRead(key: String)
    /// The result is no value.
    case secureWrite(key: String, value: Data)
    /// The result is no value.
    case secureDelete(key: String)
    /// Do the new migrations, and then all statements or none. The result is what each gave.
    case database(name: String, migrations: [String], statements: [SQLStatement])
    /// The result is the date and time where the user is.
    case now
    /// A short text that goes away, with the label of its button. The result is whether the
    /// user pressed that. An ``Engine`` shows it itself, and does not ask its
    /// ``EffectRunner``.
    case message(text: String, action: String?)
    /// Work of a ``Plugin``. The input and the result are JSON. An ``Engine`` runs it itself too.
    case plugin(name: String, input: String)
}

public struct HTTPRequest: Equatable, Sendable, Decodable {
    public let method: String
    public let url: String
    public let headers: [HTTPHeader]
    public let body: Data
}

public struct HTTPHeader: Equatable, Sendable, Codable {
    public let name: String
    public let value: String

    public init(name: String, value: String) {
        self.name = name
        self.value = value
    }
}

public enum EffectResult: Equatable, Sendable {
    /// The server answered, with any status code.
    case response(status: Int, headers: [HTTPHeader], body: Data)
    case value(Data?)
    case keys([String])
    case rows([SQLRows])
    case now(date: LocalDate, time: LocalTime)
    case message(pressed: Bool)
    case plugin(output: String)
    case failed(reason: FailureReason, message: String)

    public enum FailureReason: String, Sendable, Encodable {
        case io, timeout, url, constraint, unavailable, denied
    }
}

/// Does the work that the Rust app asks for.
@MainActor
public protocol EffectRunner {
    /// Start `effect` without waiting for it, and call `done` once when it ends.
    /// Storage effects have to be done in the order of the calls.
    func run(_ effect: Effect, done: @escaping @MainActor @Sendable (EffectResult) -> Void)
}

/// Uses `URLSession`, files, the Keychain, SQLite and the clock.
public final class NativeEffects: EffectRunner {
    private let session: URLSession
    private let storage: Storage
    private let keychain: Keychain
    private let databases: Databases
    /// Serial, so that a read sees the writes before it.
    private let queue = DispatchQueue(label: "everyrust.storage", qos: .userInitiated)
    /// Another one, so that a long query doesn't hold up the rest.
    private let databaseQueue = DispatchQueue(label: "everyrust.database", qos: .userInitiated)

    public convenience init() {
        // No cookies or cache, so that a request does the same on each platform.
        let configuration = URLSessionConfiguration.default
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        let app = Bundle.main.bundleIdentifier ?? ProcessInfo.processInfo.processName
        self.init(
            configuration: configuration,
            directory: URL.applicationSupportDirectory.appending(path: "\(app)/everyrust-storage"),
            keychainService: "\(app).everyrust-secure")
    }

    init(configuration: URLSessionConfiguration, directory: URL, keychainService: String) {
        session = URLSession(configuration: configuration)
        storage = Storage(directory: directory)
        databases = Databases(directory: directory.appending(path: "databases"))
        keychain = Keychain(
            service: keychainService,
            marker: directory.appendingPathComponent("keychain-in-use", isDirectory: false))
    }

    public func run(
        _ effect: Effect, done: @escaping @MainActor @Sendable (EffectResult) -> Void
    ) {
        if case .http(let request) = effect {
            return send(request, done: done)
        }
        if effect == .now {
            let now = Date.now
            let result = EffectResult.now(date: LocalDate(now), time: LocalTime(now))
            return DispatchQueue.main.async { done(result) }
        }
        if case .database(let name, let migrations, let statements) = effect {
            return databaseQueue.async { [databases] in
                let result = databases.run(
                    name: name, migrations: migrations, statements: statements)
                DispatchQueue.main.async { done(result) }
            }
        }
        queue.async { [storage, keychain] in
            let result =
                switch effect {
                case .secureRead, .secureWrite, .secureDelete: keychain.run(effect)
                default: storage.run(effect)
                }
            DispatchQueue.main.async { done(result) }
        }
    }

    private func send(
        _ http: HTTPRequest, done: @escaping @MainActor @Sendable (EffectResult) -> Void
    ) {
        guard let url = URL(string: http.url) else {
            return DispatchQueue.main.async { done(.failed(reason: .url, message: http.url)) }
        }
        var request = URLRequest(url: url)
        request.httpMethod = http.method
        request.httpBody = http.body.isEmpty ? nil : http.body
        for header in http.headers {
            request.addValue(header.value, forHTTPHeaderField: header.name)
        }
        session.dataTask(with: request) { data, response, error in
            let result = Self.result(data, response, error)
            DispatchQueue.main.async { done(result) }
        }.resume()
    }

    private nonisolated static func result(
        _ data: Data?, _ response: URLResponse?, _ error: (any Error)?
    ) -> EffectResult {
        if let error {
            let reason: EffectResult.FailureReason =
                switch (error as? URLError)?.code {
                case .timedOut: .timeout
                case .badURL, .unsupportedURL: .url
                default: .io
                }
            return .failed(reason: reason, message: error.localizedDescription)
        }
        guard let response = response as? HTTPURLResponse else {
            return .failed(reason: .io, message: "not an HTTP response")
        }
        let headers = response.allHeaderFields.compactMap { name, value in
            (name as? String).map { HTTPHeader(name: $0, value: "\(value)") }
        }
        return .response(status: response.statusCode, headers: headers, body: data ?? Data())
    }
}

/// Keeps secrets in the Keychain of this device. They are not in a backup, and can be read
/// only while the device is unlocked.
private struct Keychain {
    let service: String
    /// The Keychain stays when the user removes the app, but this file does not. Without it,
    /// the secrets are from an earlier installation, maybe of someone else.
    let marker: URL

    func run(_ effect: Effect) -> EffectResult {
        do {
            try forgetEarlierInstallation()
            switch effect {
            case .secureRead(let key):
                return try .value(read(key))
            case .secureWrite(let key, let value):
                try write(key, value)
                return .value(nil)
            case .secureDelete(let key):
                try check(SecItemDelete(query(key) as CFDictionary), or: errSecItemNotFound)
                return .value(nil)
            default:
                return .failed(reason: .io, message: "not a secure storage effect")
            }
        } catch {
            return .failed(reason: .io, message: error.localizedDescription)
        }
    }

    private func query(_ key: String?) -> [CFString: Any] {
        var query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword, kSecAttrService: service,
        ]
        query[kSecAttrAccount] = key
        return query
    }

    private func read(_ key: String) throws -> Data? {
        var query = query(key)
        query[kSecReturnData] = true
        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        try check(status, or: errSecItemNotFound)
        return status == errSecSuccess ? item as? Data : nil
    }

    private func write(_ key: String, _ value: Data) throws {
        let new: [CFString: Any] = [
            kSecValueData: value,
            kSecAttrAccessible: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        ]
        let status = SecItemUpdate(query(key) as CFDictionary, new as CFDictionary)
        try check(status, or: errSecItemNotFound)
        if status == errSecItemNotFound {
            let item = query(key).merging(new) { _, new in new }
            try check(SecItemAdd(item as CFDictionary, nil))
        }
    }

    private func forgetEarlierInstallation() throws {
        let files = FileManager.default
        if files.fileExists(atPath: marker.path) { return }
        var status = errSecSuccess
        // On a Mac, each call can delete only one.
        while status == errSecSuccess { status = SecItemDelete(query(nil) as CFDictionary) }
        try check(status, or: errSecItemNotFound)
        try files.createDirectory(
            at: marker.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data().write(to: marker)
    }

    private func check(_ status: OSStatus, or other: OSStatus = errSecSuccess) throws {
        if status != errSecSuccess && status != other {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(status))
        }
    }
}

/// Keeps each value in its own file.
private struct Storage {
    let directory: URL
    private let suffix = ".value"

    init(directory: URL) {
        self.directory = directory
    }

    func run(_ effect: Effect) -> EffectResult {
        do {
            switch effect {
            case .storageRead(let key):
                return try .value(read(file(key)))
            case .storageWrite(let key, let value):
                let file = file(key)
                let previous = try read(file)
                try FileManager.default.createDirectory(
                    at: directory, withIntermediateDirectories: true)
                // Atomic, so that a crash leaves the old value and not half of the new one.
                try value.write(to: file, options: .atomic)
                return .value(previous)
            case .storageDelete(let key):
                let file = file(key)
                let previous = try read(file)
                if previous != nil { try FileManager.default.removeItem(at: file) }
                return .value(previous)
            case .storageKeys:
                return try .keys(keys())
            case .http, .secureRead, .secureWrite, .secureDelete, .database, .now, .message,
                .plugin:
                return .failed(reason: .io, message: "not a storage effect")
            }
        } catch {
            return .failed(reason: .io, message: error.localizedDescription)
        }
    }

    private func read(_ file: URL) throws -> Data? {
        do {
            return try Data(contentsOf: file)
        } catch CocoaError.fileReadNoSuchFile {
            return nil
        }
    }

    private func keys() throws -> [String] {
        guard FileManager.default.fileExists(atPath: directory.path) else { return [] }
        return try FileManager.default.contentsOfDirectory(atPath: directory.path)
            .filter { $0.hasSuffix(suffix) }
            .compactMap { $0.dropLast(suffix.count).removingPercentEncoding }
    }

    /// Keys can have any characters. Capitals are escaped too, because some file
    /// systems treat "a" and "A" as the same name.
    private func file(_ key: String) -> URL {
        let name = key.utf8.map { byte in
            switch byte {
            case UInt8(ascii: "a")...UInt8(ascii: "z"), UInt8(ascii: "0")...UInt8(ascii: "9"),
                UInt8(ascii: "-"), UInt8(ascii: "_"):
                String(UnicodeScalar(byte))
            default:
                String(format: "%%%02X", byte)
            }
        }
        return directory.appendingPathComponent(name.joined() + suffix, isDirectory: false)
    }
}
