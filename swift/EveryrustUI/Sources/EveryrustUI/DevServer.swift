// Only in debug builds, so nothing of it is in an app that users get.
#if DEBUG
    import Foundation

    /// Where `everyrust run` or `everyrust dev` runs the Rust code.
    package struct DevServer: Equatable, Sendable {
        package let host: String
        package let port: UInt16
        /// The secret from the code that the user scanned. The Mac itself needs none.
        package let key: String?

        /// A simulator shares the network of the Mac.
        package static let mac = DevServer(host: "127.0.0.1", port: 7878, key: nil)

        package var isMac: Bool { key == nil }

        private init(host: String, port: UInt16, key: String?) {
            self.host = host
            self.port = port
            self.key = key
        }

        /// From `192.168.1.5:7878` and the secret. Gives nil if it is not in a local network.
        private init?(address: String, key: String) {
            let parts = address.split(separator: ":", omittingEmptySubsequences: false)
            guard parts.count == 2, let port = UInt16(parts[1]), port > 0,
                Self.isLocal(String(parts[0])), key.count == 32, key.allSatisfy(\.isHexDigit)
            else { return nil }
            self.init(host: String(parts[0]), port: port, key: key)
        }

        /// From `text`.
        package init?(text: String) {
            let parts = text.split(separator: " ")
            guard parts.count == 2 else { return nil }
            self.init(address: String(parts[0]), key: String(parts[1]))
        }

        /// To keep it, for the next start of the app.
        package var text: String { "\(host):\(port) \(key ?? "")" }

        package static func isLink(_ url: URL) -> Bool {
            url.scheme?.lowercased().hasPrefix("everyrust-dev.") == true
        }

        /// From the link of the page that the user opened with the scan.
        package init?(link: URL) {
            guard Self.isLink(link), link.host() == "connect",
                let items = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems,
                let address = items.first(where: { $0.name == "at" })?.value,
                let key = items.first(where: { $0.name == "key" })?.value
            else { return nil }
            self.init(address: address, key: key)
        }

        /// Anybody can make a link, so it can't lead out of the network at home or at work.
        private static func isLocal(_ host: String) -> Bool {
            let texts = host.split(separator: ".", omittingEmptySubsequences: false)
            let bytes = texts.compactMap { UInt8($0) }
            // `010` could be read as 8.
            guard texts.count == 4, bytes.count == 4, zip(texts, bytes).allSatisfy({ $0 == String($1) }) else {
                return false
            }
            return switch (bytes[0], bytes[1]) {
            case (10, _), (172, 16...31), (192, 168), (169, 254): true
            default: false
            }
        }
    }
#endif
