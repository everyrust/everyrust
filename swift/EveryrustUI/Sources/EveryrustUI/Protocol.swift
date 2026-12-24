import Foundation

// The Swift side of the types in `everyrust_ui`: `Widget`, `Patch` and `UiEvent`.

public typealias NodeID = UInt64

enum Widget: Equatable {
    case text(value: String, style: TextStyle)
    case button(label: String, icon: IconName?, style: ButtonStyle)
    case textField(label: String, value: String, multiline: Bool)
    case icon(name: IconName, label: String)
    case row
    case column
    case list(deletable: Bool)
    case tabs(selected: Int)
    case tab(title: String, icon: IconName)
    case navigation
    case screen(title: String)
    case toolbar

    enum TextStyle: String, Decodable { case title, headline, body, caption }
    enum ButtonStyle: String, Decodable { case standard, primary, destructive }
    enum IconName: String, Decodable { case add, delete, edit, list, note, search, settings }
}

extension Widget: Decodable {
    private enum Keys: String, CodingKey {
        case type, value, style, label, icon, multiline, name, deletable, selected, title
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "text":
            self = try .text(
                value: c.decode(String.self, forKey: .value),
                style: c.decode(TextStyle.self, forKey: .style))
        case "button":
            self = try .button(
                label: c.decode(String.self, forKey: .label),
                icon: c.decodeIfPresent(IconName.self, forKey: .icon),
                style: c.decode(ButtonStyle.self, forKey: .style))
        case "textField":
            self = try .textField(
                label: c.decode(String.self, forKey: .label),
                value: c.decode(String.self, forKey: .value),
                multiline: c.decode(Bool.self, forKey: .multiline))
        case "icon":
            self = try .icon(
                name: c.decode(IconName.self, forKey: .name),
                label: c.decode(String.self, forKey: .label))
        case "row": self = .row
        case "column": self = .column
        case "list": self = try .list(deletable: c.decode(Bool.self, forKey: .deletable))
        case "tabs": self = try .tabs(selected: c.decode(Int.self, forKey: .selected))
        case "tab":
            self = try .tab(
                title: c.decode(String.self, forKey: .title),
                icon: c.decode(IconName.self, forKey: .icon))
        case "navigation": self = .navigation
        case "screen": self = try .screen(title: c.decode(String.self, forKey: .title))
        case "toolbar": self = .toolbar
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown widget \(type)")
        }
    }
}

struct WireNode: Decodable {
    let id: NodeID
    let widget: Widget
    let children: [WireNode]
}

enum Patch: Decodable {
    case root(WireNode)
    case update(id: NodeID, widget: Widget)
    case insert(parent: NodeID, before: NodeID?, node: WireNode)
    case move(parent: NodeID, id: NodeID, before: NodeID?)
    case remove(parent: NodeID, id: NodeID)

    private enum Keys: String, CodingKey { case op, id, parent, before, node, widget }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let op = try c.decode(String.self, forKey: .op)
        switch op {
        case "root": self = try .root(c.decode(WireNode.self, forKey: .node))
        case "update":
            self = try .update(
                id: c.decode(NodeID.self, forKey: .id),
                widget: c.decode(Widget.self, forKey: .widget))
        case "insert":
            self = try .insert(
                parent: c.decode(NodeID.self, forKey: .parent),
                before: c.decodeIfPresent(NodeID.self, forKey: .before),
                node: c.decode(WireNode.self, forKey: .node))
        case "move":
            self = try .move(
                parent: c.decode(NodeID.self, forKey: .parent),
                id: c.decode(NodeID.self, forKey: .id),
                before: c.decodeIfPresent(NodeID.self, forKey: .before))
        case "remove":
            self = try .remove(
                parent: c.decode(NodeID.self, forKey: .parent),
                id: c.decode(NodeID.self, forKey: .id))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .op, in: c, debugDescription: "unknown patch \(op)")
        }
    }
}

struct Reply: Decodable {
    let patches: [Patch]
    let error: String?
}

struct UIEvent: Encodable {
    let node: NodeID
    let action: Action

    enum Action: Encodable {
        case press
        case change(text: String)
        case select(index: Int)
        case back(depth: Int)
        case delete(row: NodeID)

        private enum Keys: String, CodingKey { case type, text, index, depth, row }

        func encode(to encoder: any Encoder) throws {
            var c = encoder.container(keyedBy: Keys.self)
            switch self {
            case .press:
                try c.encode("press", forKey: .type)
            case .change(let text):
                try c.encode("change", forKey: .type)
                try c.encode(text, forKey: .text)
            case .select(let index):
                try c.encode("select", forKey: .type)
                try c.encode(index, forKey: .index)
            case .back(let depth):
                try c.encode("back", forKey: .type)
                try c.encode(depth, forKey: .depth)
            case .delete(let row):
                try c.encode("delete", forKey: .type)
                try c.encode(row, forKey: .row)
            }
        }
    }
}
