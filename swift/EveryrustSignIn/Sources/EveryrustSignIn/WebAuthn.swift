import Foundation

// The JSON of WebAuthn, which the server and the browsers use. iOS has no types for it.

/// Bytes, which are base64url without `=` in this JSON.
struct Base64URL: Codable, Equatable {
    let data: Data

    init(_ data: Data) { self.data = data }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
            .replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
            .replacingOccurrences(of: "=", with: "")
        let padding = String(repeating: "=", count: (4 - text.count % 4) % 4)
        guard let data = Data(base64Encoded: text + padding) else {
            throw DecodingError.dataCorruptedError(
                in: container, debugDescription: "this is not base64url")
        }
        self.data = data
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(
            data.base64EncodedString()
                .replacingOccurrences(of: "+", with: "-")
                .replacingOccurrences(of: "/", with: "_")
                .replacingOccurrences(of: "=", with: ""))
    }
}

struct KnownKey: Decodable { let id: Base64URL }

struct CreationOptions: Decodable {
    struct Website: Decodable { let id: String? }
    struct User: Decodable {
        let id: Base64URL
        let name: String
        let displayName: String?
    }
    struct Selection: Decodable { let userVerification: String? }

    let challenge: Base64URL
    let rp: Website
    let user: User
    let excludeCredentials: [KnownKey]?
    let authenticatorSelection: Selection?
    let attestation: String?
}

struct RequestOptions: Decodable {
    let challenge: Base64URL
    let rpId: String?
    let allowCredentials: [KnownKey]?
    let userVerification: String?
}

struct PasskeyAnswer<Response: Encodable>: Encodable {
    struct Extensions: Encodable {}

    let id: Base64URL
    let rawId: Base64URL
    let type = "public-key"
    let authenticatorAttachment: String
    let clientExtensionResults = Extensions()
    let response: Response

    init(id: Data, isOnThisDevice: Bool, response: Response) {
        self.id = Base64URL(id)
        rawId = Base64URL(id)
        authenticatorAttachment = isOnThisDevice ? "platform" : "cross-platform"
        self.response = response
    }

    func json() throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return String(decoding: try encoder.encode(self), as: UTF8.self)
    }
}

struct Registration: Encodable {
    let clientDataJSON: Base64URL
    let attestationObject: Base64URL
    /// A passkey of iOS is in the iCloud Keychain, and can sign in on other devices with a code.
    let transports = ["hybrid", "internal"]
}

struct Assertion: Encodable {
    let clientDataJSON: Base64URL
    let authenticatorData: Base64URL
    let signature: Base64URL
    let userHandle: Base64URL
}

struct NoWebsite: LocalizedError {
    var errorDescription: String? { "the options don't say which website the passkey is for" }
}
