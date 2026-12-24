import Foundation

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
    /// The result is the date and time where the user is.
    case now
    /// A short text that goes away, with the label of its button. The result is whether the
    /// user pressed that. An ``Engine`` shows it itself, and does not ask its
    /// ``EffectRunner``.
    case message(text: String, action: String?)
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
    case now(date: LocalDate, time: LocalTime)
    case message(pressed: Bool)
    case failed(reason: FailureReason, message: String)

    public enum FailureReason: String, Sendable, Encodable { case io, timeout, url }
}

/// Does the work that the Rust app asks for.
@MainActor
public protocol EffectRunner {
    /// Start `effect` without waiting for it, and call `done` once when it ends.
    /// Storage effects have to be done in the order of the calls.
    func run(_ effect: Effect, done: @escaping @MainActor @Sendable (EffectResult) -> Void)
}

/// Uses `URLSession`, files and the clock.
public final class NativeEffects: EffectRunner {
    private let session: URLSession
    private let storage: Storage
    /// Serial, so that a read sees the writes before it.
    private let queue = DispatchQueue(label: "everyrust.storage", qos: .userInitiated)

    public convenience init() {
        // No cookies or cache, so that a request does the same on each platform.
        let configuration = URLSessionConfiguration.default
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        let app = Bundle.main.bundleIdentifier ?? ProcessInfo.processInfo.processName
        self.init(
            configuration: configuration,
            directory: URL.applicationSupportDirectory.appending(path: "\(app)/everyrust-storage"))
    }

    init(configuration: URLSessionConfiguration, directory: URL) {
        session = URLSession(configuration: configuration)
        storage = Storage(directory: directory)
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
        queue.async { [storage] in
            let result = storage.run(effect)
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
            case .http, .now, .message:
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
