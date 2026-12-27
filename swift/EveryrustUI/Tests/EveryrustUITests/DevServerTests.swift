import Foundation
import Testing

@testable import EveryrustUI

struct DevServerTests {
    private let key = String(repeating: "a1", count: 16)

    private func server(_ address: String, key: String? = nil) -> DevServer? {
        let key = key ?? self.key
        let link = "everyrust-dev.com.example.app://connect?at=\(address)&key=\(key)"
        return URL(string: link).flatMap(DevServer.init(link:))
    }

    @Test func aScanGivesTheComputer() throws {
        let scanned = try #require(server("192.168.1.5:7878"))
        #expect(scanned.host == "192.168.1.5" && scanned.port == 7878 && scanned.key == key)
        #expect(!scanned.isMac)
        #expect(DevServer(text: scanned.text) == scanned)
        #expect(server("10.0.0.2:7878") != nil && server("172.20.10.2:7878") != nil)
    }

    @Test(arguments: [
        "8.8.8.8:7878", "172.32.0.1:7878", "example.com:7878", "192.168.1.5", "192.168.1.5:0",
        "192.168.1:7878", "192.168.01.5:7878", "192.168.1.5.example.com:7878", "192.168.1.5:99999",
    ])
    func onlyAComputerInTheNetworkCounts(address: String) {
        #expect(server(address) == nil)
    }

    @Test func otherLinksAreForTheApp() throws {
        #expect(server("192.168.1.5:7878", key: "short") == nil)
        #expect(!DevServer.isLink(try #require(URL(string: "teashop://connect?at=10.0.0.2:7878"))))
        #expect(DevServer(text: "") == nil)
    }
}
