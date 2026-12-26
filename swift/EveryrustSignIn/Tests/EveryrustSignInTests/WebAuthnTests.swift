import Foundation
import Testing

@testable import EveryrustSignIn

@Test func optionsOfAServerAreRead() throws {
    let json = """
        {"rp":{"name":"Tea","id":"tea.example"},"user":{"id":"-_8","name":"dema","displayName":"Dema"},
        "challenge":"AAECAw==","pubKeyCredParams":[{"type":"public-key","alg":-7}],"timeout":60000,
        "excludeCredentials":[{"type":"public-key","id":"Bw"}],
        "authenticatorSelection":{"residentKey":"required","userVerification":"required"}}
        """
    let options = try JSONDecoder().decode(CreationOptions.self, from: Data(json.utf8))
    #expect(options.rp.id == "tea.example")
    #expect(options.user.id.data == Data([0xFB, 0xFF]))
    #expect(options.challenge.data == Data([0, 1, 2, 3]))
    #expect(options.excludeCredentials?.map(\.id.data) == [Data([7])])
    #expect(options.authenticatorSelection?.userVerification == "required")

    let request = #"{"challenge":"AAECAw","rpId":"tea.example"}"#
    let use = try JSONDecoder().decode(RequestOptions.self, from: Data(request.utf8))
    #expect(use.rpId == "tea.example" && use.allowCredentials == nil)
}

@Test func wrongBase64IsAnError() {
    let json = #"{"challenge":"***"}"#
    #expect(throws: DecodingError.self) {
        try JSONDecoder().decode(RequestOptions.self, from: Data(json.utf8))
    }
}

@Test func theAnswerIsWhatServersExpect() throws {
    let bytes = Base64URL(Data([0xFB, 0xFF]))
    let answer = PasskeyAnswer(
        id: Data([7]), isOnThisDevice: true,
        response: Assertion(
            clientDataJSON: bytes, authenticatorData: bytes, signature: bytes, userHandle: bytes))
    #expect(
        try answer.json() == """
            {"authenticatorAttachment":"platform","clientExtensionResults":{},"id":"Bw","rawId":"Bw",\
            "response":{"authenticatorData":"-_8","clientDataJSON":"-_8","signature":"-_8",\
            "userHandle":"-_8"},"type":"public-key"}
            """)
}
