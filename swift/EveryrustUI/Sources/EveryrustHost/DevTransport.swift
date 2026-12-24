// Only in debug builds, so nothing of it is in an app that users get.
#if DEBUG
    import EveryrustUI
    import Foundation

    /// Asks the Rust code that `everyrust dev` runs on the Mac. It is there again after each
    /// change of the code, in the same place, and then the open app shows it.
    @MainActor
    final class DevTransport: Transport {
        private let calls: Connection
        private let changes: Connection
        /// The Rust code in the app, for when the server is stopped.
        private let own: any Transport
        private var isConnected = true

        /// Gives nil if no server is there for the app `name`.
        init?(name: String, own: any Transport) {
            guard let calls = Connection(for: "calls", name: name),
                let changes = Connection(for: "changes", name: name)
            else { return nil }
            self.calls = calls
            self.changes = changes
            self.own = own
        }

        func start() -> Data { ask("s") }

        func dispatch(_ event: Data) -> Data {
            isConnected ? ask("d", event) : own.dispatch(event)
        }

        func resolve(_ response: Data) -> Data {
            isConnected ? ask("r", response) : own.resolve(response)
        }

        func onReload(_ show: @escaping @MainActor (Data) -> Void) {
            let changes = changes
            Thread.detachNewThread {
                while changes.read() != nil {
                    DispatchQueue.main.async { show(self.ask("l")) }
                }
                DispatchQueue.main.async {
                    print("`everyrust dev` was stopped, so the app starts again with its own code")
                    self.isConnected = false
                    show(self.own.start())
                }
            }
        }

        private func ask(_ kind: String, _ content: Data = Data()) -> Data {
            // If the server is gone, `onReload` finds out too.
            calls.write(Data(kind.utf8) + content) ? calls.read() ?? .lost : .lost
        }
    }

    extension Data {
        fileprivate static let lost = Data(
            #"{"patches":[],"effects":[],"error":"the development server is gone"}"#.utf8)
    }

    /// Sends and receives messages that have their length in front.
    private final class Connection: Sendable {
        private let socket: Int32

        init?(for purpose: String, name: String) {
            socket = Darwin.socket(AF_INET, SOCK_STREAM, 0)
            guard socket >= 0 else { return nil }
            var yes: Int32 = 1
            let size = socklen_t(MemoryLayout<Int32>.size)
            setsockopt(socket, SOL_SOCKET, SO_NOSIGPIPE, &yes, size)
            setsockopt(socket, IPPROTO_TCP, TCP_NODELAY, &yes, size)

            // A simulator shares the network of the Mac.
            var address = sockaddr_in()
            address.sin_family = sa_family_t(AF_INET)
            address.sin_port = in_port_t(7878).bigEndian
            address.sin_addr.s_addr = inet_addr("127.0.0.1")
            let result = withUnsafePointer(to: &address) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    connect(socket, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
                }
            }
            guard result == 0 else { return nil }
            wait(seconds: 2)
            guard write(Data("everyrust 1\n\(purpose)\n\(name)".utf8)),
                read() == Data("welcome".utf8)
            else { return nil }
            wait(seconds: 0)
        }

        deinit { close(socket) }

        /// How long to wait for an answer. 0 is without an end.
        private func wait(seconds: Int) {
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
