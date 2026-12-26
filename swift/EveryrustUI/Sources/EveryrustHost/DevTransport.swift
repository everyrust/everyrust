// Only in debug builds, so nothing of it is in an app that users get.
#if DEBUG
    import EveryrustUI
    import Foundation
    import SwiftUI

    /// Asks the Rust code that `everyrust run` or `everyrust dev` runs on the Mac. It is there
    /// again after each change of the code, in the same place, and then the open app shows it.
    @MainActor
    final class DevTransport: Transport {
        private let name: String
        /// The Rust code in the app, for when there is no server.
        private let own: any Transport
        private var session: DevSession?
        /// The one that `everyrust run` gave this app. It is tried again while iOS asks the user
        /// if the app may use the local network.
        private var wanted: DevServer?
        private var show: (@MainActor (Data) -> Void)?

        init(name: String, own: any Transport) {
            self.name = name
            self.own = own
            let given = ProcessInfo.processInfo.environment["EVERYRUST_DEV"]
                .flatMap(DevServer.init(text:))
            let saved = UserDefaults.standard.string(forKey: Self.saved)
                .flatMap(DevServer.init(text:))
            for server in [given, saved, .mac].compactMap(\.self) {
                session = DevSession(server, name: name)
                if session != nil { break }
            }
            if session == nil { wanted = given }
            // Its secret is new each time, so an old one is of no use.
            if session?.server != saved { UserDefaults.standard.removeObject(forKey: Self.saved) }
        }

        private static let saved = "everyrust.dev"

        func start() -> Data { session?.ask("s") ?? own.start() }

        func dispatch(_ event: Data) -> Data { session?.ask("d", event) ?? own.dispatch(event) }

        func resolve(_ response: Data) -> Data {
            session?.ask("r", response) ?? own.resolve(response)
        }

        func onReload(_ show: @escaping @MainActor (Data) -> Void) {
            self.show = show
            if let session { listen(to: session) }
            if let wanted { Task { await connect(to: wanted, tries: 30) } }
        }

        /// Shows the app from `server`. Gives false if it is not there.
        @discardableResult
        func connect(to server: DevServer, tries: Int) async -> Bool {
            let name = name
            let before = session
            for number in 1...tries {
                let new = await Task.detached { DevSession(server, name: name) }.value
                if let new {
                    // Meanwhile, the user could have scanned another one.
                    guard session === before else {
                        new.end()
                        return false
                    }
                    session?.end()
                    session = new
                    UserDefaults.standard.set(server.text, forKey: Self.saved)
                    show?(new.ask("s"))
                    listen(to: new)
                    return true
                }
                if number < tries { try? await Task.sleep(for: .seconds(1)) }
            }
            return false
        }

        private func listen(to session: DevSession) {
            Thread.detachNewThread {
                while session.waitForChange() {
                    DispatchQueue.main.async {
                        if self.session === session { self.show?(session.ask("l")) }
                    }
                }
                DispatchQueue.main.async { self.lost(session) }
            }
        }

        private func lost(_ old: DevSession) {
            // The user could have scanned another one.
            guard session === old else { return }
            Task {
                // iOS ends the connection when the iPhone is locked, or the user is in another
                // app for long.
                if !old.server.isMac, await connect(to: old.server, tries: 5) { return }
                guard session === old else { return }
                print("The computer is gone, so the app starts again with its own code")
                session = nil
                show?(own.start())
            }
        }
    }

    /// Asks the user before the app connects to the computer whose code they scanned.
    struct DevConnect: ViewModifier {
        let transport: DevTransport
        @State private var scanned: DevServer?
        @State private var isAsking = false
        @State private var hasFailed = false

        func body(content: Content) -> some View {
            content
                .onOpenURL { url in
                    guard let server = DevServer(link: url) else { return }
                    scanned = server
                    isAsking = true
                }
                .alert("Connect to a computer?", isPresented: $isAsking, presenting: scanned) {
                    server in
                    Button("Connect") {
                        Task { hasFailed = !(await transport.connect(to: server, tries: 20)) }
                    }
                    Button("Cancel", role: .cancel) {}
                } message: { server in
                    Text(
                        "This debug app will run the code from \(server.host), which can then use what is saved in the app. Only do this if you scanned your own code."
                    )
                }
                .alert("Could not connect", isPresented: $hasFailed) {
                } message: {
                    Text(
                        "The iPhone has to be in the same Wi-Fi as the computer, and the app needs Local Network in its settings. After a new start of the command, scan the code again."
                    )
                }
        }
    }

    /// The two connections to a server.
    private final class DevSession: Sendable {
        let server: DevServer
        private let calls: Connection
        private let changes: Connection

        /// Gives nil if no server is there for the app `name`.
        init?(_ server: DevServer, name: String) {
            guard let calls = Connection(to: server, for: "calls", name: name),
                let changes = Connection(to: server, for: "changes", name: name)
            else { return nil }
            self.server = server
            self.calls = calls
            self.changes = changes
        }

        func ask(_ kind: String, _ content: Data = Data()) -> Data {
            // Nothing says when a phone loses its Wi-Fi, and the app must not wait for ever.
            // Starting the app again and going back to where it was takes longer.
            if !server.isMac { calls.wait(seconds: kind == "s" || kind == "l" ? 60 : 10) }
            if calls.write(Data(kind.utf8) + content), let answer = calls.read() { return answer }
            // An answer that comes later would be taken for that of the next question.
            end()
            return Data(
                #"{"patches":[],"effects":[],"error":"the computer does not answer"}"#.utf8)
        }

        func waitForChange() -> Bool { changes.read() != nil }

        /// Whoever waits for a change then finds out.
        func end() {
            calls.end()
            changes.end()
        }
    }

    /// Sends and receives messages that have their length in front.
    private final class Connection: Sendable {
        private let socket: Int32

        init?(to server: DevServer, for purpose: String, name: String) {
            socket = Darwin.socket(AF_INET, SOCK_STREAM, 0)
            guard socket >= 0 else { return nil }
            var yes: Int32 = 1
            var seconds: Int32 = 2
            let size = socklen_t(MemoryLayout<Int32>.size)
            setsockopt(socket, SOL_SOCKET, SO_NOSIGPIPE, &yes, size)
            setsockopt(socket, IPPROTO_TCP, TCP_NODELAY, &yes, size)
            setsockopt(socket, IPPROTO_TCP, TCP_CONNECTIONTIMEOUT, &seconds, size)
            // Finds out that the computer is gone, although nothing is sent.
            setsockopt(socket, SOL_SOCKET, SO_KEEPALIVE, &yes, size)
            var (pause, interval, probes): (Int32, Int32, Int32) = (10, 5, 3)
            setsockopt(socket, IPPROTO_TCP, TCP_KEEPALIVE, &pause, size)
            setsockopt(socket, IPPROTO_TCP, TCP_KEEPINTVL, &interval, size)
            setsockopt(socket, IPPROTO_TCP, TCP_KEEPCNT, &probes, size)

            var address = sockaddr_in()
            address.sin_family = sa_family_t(AF_INET)
            address.sin_port = in_port_t(server.port).bigEndian
            address.sin_addr.s_addr = inet_addr(server.host)
            let result = withUnsafePointer(to: &address) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    connect(socket, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
                }
            }
            guard result == 0 else { return nil }
            wait(seconds: 2)
            var hello = "everyrust 1\n\(purpose)\n\(name)"
            if let key = server.key { hello += "\n\(key)" }
            guard write(Data(hello.utf8)), read() == Data("welcome".utf8) else { return nil }
            wait(seconds: 0)
        }

        deinit { close(socket) }

        func end() { shutdown(socket, SHUT_RDWR) }

        /// How long to wait for an answer. 0 is without an end.
        func wait(seconds: Int) {
            var time = timeval(tv_sec: seconds, tv_usec: 0)
            setsockopt(
                socket, SOL_SOCKET, SO_RCVTIMEO, &time, socklen_t(MemoryLayout<timeval>.size))
        }

        func write(_ message: Data) -> Bool {
            let length = withUnsafeBytes(of: UInt32(message.count).bigEndian) { Data($0) }
            return (length + message).withUnsafeBytes { bytes in
                var sent = 0
                while sent < bytes.count {
                    let count = send(socket, bytes.baseAddress! + sent, bytes.count - sent, 0)
                    guard count > 0 else { return false }
                    sent += count
                }
                return true
            }
        }

        func read() -> Data? {
            guard let length = read(count: 4) else { return nil }
            return read(count: length.reduce(0) { $0 << 8 | Int($1) })
        }

        private func read(count: Int) -> Data? {
            var data = Data(count: count)
            let isWhole = data.withUnsafeMutableBytes { bytes in
                var received = 0
                while received < count {
                    let new = recv(socket, bytes.baseAddress! + received, count - received, 0)
                    guard new > 0 else { return false }
                    received += new
                }
                return true
            }
            return isWhole ? data : nil
        }
    }
#endif
