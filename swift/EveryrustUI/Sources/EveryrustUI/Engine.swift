import Foundation
import Observation
import OSLog
import SwiftUI

/// Sends events to the Rust app, and returns its replies.
///
/// The calls are synchronous, so a text field never shows a value that the app
/// has not seen yet.
@MainActor
public protocol Transport {
    func start() -> Data
    func dispatch(_ event: Data) -> Data
    /// Gives the app the result of an effect.
    func resolve(_ response: Data) -> Data
    /// Calls `show` with the whole UI when the app has new code. This is only for development.
    func onReload(_ show: @escaping @MainActor (Data) -> Void)
}

extension Transport {
    public func onReload(_ show: @escaping @MainActor (Data) -> Void) {}
}

/// A node on screen. SwiftUI redraws only the views that read what changed.
@MainActor
@Observable
final class UINode: Identifiable {
    nonisolated let id: NodeID
    var widget: Widget
    /// Take all the free width.
    var fill: Bool
    var children: [UINode]

    init(id: NodeID, widget: Widget, fill: Bool, children: [UINode]) {
        self.id = id
        self.widget = widget
        self.fill = fill
        self.children = children
    }
}

extension UINode: Hashable {
    nonisolated static func == (lhs: UINode, rhs: UINode) -> Bool { lhs === rhs }
    nonisolated func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

/// Holds the UI tree of a Rust app, and keeps it up to date.
@MainActor
@Observable
public final class Engine {
    private(set) var root: UINode?
    private(set) var theme: Theme?
    /// The short message that the user sees now.
    private(set) var message: ShortMessage?
    /// Set if the app and the renderer don't understand each other.
    private(set) var failure: String?

    @ObservationIgnored private var nodes: [NodeID: UINode] = [:]
    @ObservationIgnored private let transport: any Transport
    @ObservationIgnored private let effects: any EffectRunner
    @ObservationIgnored package let plugins: PluginRegistry
    @ObservationIgnored private let log = Logger(subsystem: "everyrust", category: "ui")

    public init(
        transport: any Transport, effects: any EffectRunner = NativeEffects(),
        plugins: [any Plugin] = []
    ) {
        self.plugins = PluginRegistry(plugins)
        self.transport = transport
        self.effects = effects
        receive(transport.start())
        self.plugins.onOpen = { [weak self] in self?.open($0) }
        self.plugins.onBackground = { [weak self] in self?.background($0) ?? false }
        self.plugins.onBackgroundEnded = { [weak self] in self?.backgroundEnded($0) }
        transport.onReload { [weak self] reply in
            self?.failure = nil
            self?.receive(reply)
        }
    }

    func send(_ node: UINode, _ action: UIEvent.Action) {
        do {
            let event = try JSONEncoder().encode(UIEvent(node: node.id, action: action))
            receive(transport.dispatch(event))
        } catch {
            fail(error)
        }
    }

    /// Looks at every node, so don't ask while drawing.
    var hasSheet: Bool { nodes.values.contains { $0.widget == .sheet } }

    /// Tell the app how wide its window is.
    func resize(width: CGFloat) {
        guard let root else { return }
        send(root, .resize(width: Int(width)))
    }

    /// Tell the app that the user sees it, or no longer.
    package func change(to phase: ScenePhase) {
        // `inactive` is for example while a system question is above the app.
        guard let root, phase != .inactive else { return }
        send(root, .phase(foreground: phase == .active))
    }

    /// Tell the app that the device has a network, or no longer.
    func change(online: Bool) {
        guard let root else { return }
        send(root, .online(online))
    }

    /// The user opened a link to the app.
    func open(_ url: URL) {
        guard let root else { return }
        send(root, .link(url: url.absoluteString))
    }

    /// The system gives the app time for its work with this name. Gives false if the app can't
    /// take it, for example because its `export_app!` has no `background`.
    func background(_ name: String) -> Bool {
        tell(.background(name: name))
    }

    /// The time for the work with this name is over.
    func backgroundEnded(_ name: String) {
        tell(.backgroundEnded(name: name))
    }

    /// Sends an event that the user did not cause. Gives false if the app rejected it.
    @discardableResult
    private func tell(_ action: UIEvent.Action) -> Bool {
        guard let root else { return false }
        do {
            let event = UIEvent(node: root.id, action: action)
            return receive(transport.dispatch(try JSONEncoder().encode(event)))
        } catch {
            fail(error)
            return false
        }
    }

    private func resolve(_ id: UInt64, _ result: EffectResult) {
        do {
            let response = try JSONEncoder().encode(EffectResponse(id: id, result: result))
            receive(transport.resolve(response))
        } catch {
            fail(error)
        }
    }

    /// Gives false if the app rejected the event.
    @discardableResult
    private func receive(_ data: Data) -> Bool {
        do {
            let reply = try JSONDecoder().decode(Reply.self, from: data)
            if let error = reply.error {
                // For example a tap on a row that is being removed.
                log.warning("The app rejected an event: \(error)")
            }
            if let theme = reply.theme { self.theme = theme }
            if root != nil, reply.patches.contains(where: \.changesStructure) {
                try withAnimation { try apply(reply.patches) }
            } else {
                try apply(reply.patches)
            }
            for request in reply.effects {
                if case .message(let text, let action) = request.effect {
                    show(ShortMessage(id: request.id, text: text, action: action))
                    continue
                }
                if case .plugin(let name, let input) = request.effect {
                    Task { await resolve(request.id, plugins.run(name, input)) }
                    continue
                }
                effects.run(request.effect) { [weak self] in self?.resolve(request.id, $0) }
            }
            return reply.error == nil
        } catch {
            fail(error)
            return false
        }
    }

    private func show(_ message: ShortMessage) {
        if let old = self.message { close(old, pressed: false) }
        withAnimation { self.message = message }
    }

    /// The time of the message is over, or the user pressed its button.
    func close(_ message: ShortMessage, pressed: Bool) {
        // A press can come while it goes away.
        guard self.message == message else { return }
        withAnimation { self.message = nil }
        resolve(message.id, .message(pressed: pressed))
    }

    private func fail(_ error: any Error) {
        log.error("The UI can't be updated: \(error)")
        failure = String(describing: error)
    }

    private func node(_ id: NodeID) throws -> UINode {
        guard let node = nodes[id] else { throw UnknownNode(id: id) }
        return node
    }

    private func apply(_ patches: [Patch]) throws {
        // Collect the changes to each list of children, so that a view that shows
        // the list is told once and not for each row.
        var edits: [NodeID: ChildrenEdit] = [:]
        func edit(_ parent: NodeID, _ change: (inout ChildrenEdit) throws -> Void) throws {
            var edit = try edits.removeValue(forKey: parent) ?? ChildrenEdit(node(parent))
            try change(&edit)
            edits[parent] = edit
        }

        for patch in patches {
            switch patch {
            case .root(let wire):
                nodes.removeAll()
                edits.removeAll()
                root = mount(wire)
            case .update(let id, let widget, let fill):
                let node = try node(id)
                node.widget = widget
                if node.fill != fill { node.fill = fill }
            case .insert(let parent, let before, let wire):
                let node = mount(wire)
                try edit(parent) { try $0.place(node, before: before) }
            case .move(let parent, let id, let before):
                let node = try node(id)
                try edit(parent) { try $0.move(node, before: before) }
            case .remove(let parent, let id):
                let node = try node(id)
                try edit(parent) { $0.remove(node) }
                forget(node)
            }
        }
        for var edit in edits.values {
            edit.commit()
        }
    }

    private func mount(_ wire: WireNode) -> UINode {
        let node = UINode(
            id: wire.id, widget: wire.widget, fill: wire.fill, children: wire.children.map(mount))
        nodes[wire.id] = node
        return node
    }

    private func forget(_ node: UINode) {
        nodes[node.id] = nil
        node.children.forEach(forget)
    }
}

private struct UnknownNode: Error { let id: NodeID }

/// The new children of one node, while a reply is applied.
@MainActor
private struct ChildrenEdit {
    private let parent: UINode
    private var children: [UINode]
    private var removed: Set<UINode> = []
    /// Where the last child was placed. Rust places children from last to first,
    /// so the next position is here or to the left.
    private var cursor: Int

    init(_ parent: UINode) {
        self.parent = parent
        children = parent.children
        cursor = children.count
    }

    mutating func remove(_ node: UINode) {
        removed.insert(node)
    }

    mutating func move(_ node: UINode, before: NodeID?) throws {
        finishRemoving()
        guard let index = children.firstIndex(of: node) else { throw UnknownNode(id: node.id) }
        children.remove(at: index)
        try place(node, before: before)
    }

    mutating func place(_ node: UINode, before: NodeID?) throws {
        finishRemoving()
        if let before {
            let end = min(cursor + 1, children.count)
            guard
                let index = children[..<end].lastIndex(where: { $0.id == before })
                    ?? children.firstIndex(where: { $0.id == before })
            else { throw UnknownNode(id: before) }
            cursor = index
        } else {
            cursor = children.count
        }
        children.insert(node, at: cursor)
    }

    mutating func commit() {
        finishRemoving()
        parent.children = children
    }

    private mutating func finishRemoving() {
        guard !removed.isEmpty else { return }
        children.removeAll(where: removed.contains)
        removed.removeAll()
        cursor = children.count
    }
}

extension Patch {
    fileprivate var changesStructure: Bool {
        if case .update = self { false } else { true }
    }
}
