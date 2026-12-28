import Foundation

// The Swift side of the types in `everyrust_ui`: `Widget`, `Patch`, `UiEvent`
// and the effects.

public typealias NodeID = UInt64

enum Widget: Equatable {
    case text(value: String, style: TextStyle)
    case dateText(value: LocalDate, style: TextStyle)
    case timeText(value: LocalTime, style: TextStyle)
    case button(label: String, icon: IconName?, style: ButtonStyle, disabled: Bool)
    case textField(TextField)
    case icon(name: IconName, label: String)
    case row(gap: Gap, align: Align)
    case column(gap: Gap, align: Align)
    case list(deletable: Bool, actions: [RowAction])
    case tabs(selected: Int)
    case tab(title: String, icon: IconName, badge: Int)
    case navigation
    case screen(title: String)
    case toolbar
    case search(label: String, value: String)
    case image(source: String, label: String, size: ImageSize)
    case video(url: String, label: String, width: Int, height: Int)
    case toggle(label: String, on: Bool)
    case checkbox(label: String, on: Bool)
    case stepper(Stepper)
    case datePicker(DatePicker)
    case dateRangePicker(DateRangePicker)
    case timePicker(TimePicker)
    case select(Select)
    case multiSelect(MultiSelect)
    case card(press: String?)
    case accordion
    case section(title: String, open: Bool)
    case grid(columns: Int, gap: Gap)
    case cell(columns: Int)
    /// Its child comes, goes and changes with an animation. It has none while nothing is shown.
    case animated(transition: Transition)
    case sheet
    case alert(title: String, message: String, close: String)
    /// The input is JSON for the ``Plugin`` that draws it.
    case plugin(name: String, input: String)

    struct TextField: Decodable, Equatable {
        let label: String
        var value: String
        let multiline: Bool
        let kind: FieldKind
        let error: String?
        /// Nil if the field never suggests anything.
        let suggestions: [String]?
    }

    /// A button for each row of a list.
    struct RowAction: Decodable, Equatable {
        let label: String
        let icon: IconName
    }

    struct Stepper: Decodable, Equatable {
        let label: String
        var value: Int
        let min: Int
        let max: Int
        /// The label is only for assistive technology.
        let compact: Bool
    }

    struct DatePicker: Decodable, Equatable {
        let label: String
        var value: LocalDate?
        /// The first and the last day that the user can choose.
        let min: LocalDate?
        let max: LocalDate?
        let error: String?
    }

    struct DateRangePicker: Decodable, Equatable {
        struct Days: Decodable, Equatable {
            var first: LocalDate
            var last: LocalDate
        }

        let label: String
        /// What the first and the last day are called.
        let names: [String]
        var value: Days?
        /// The first and the last day that the user can choose.
        let min: LocalDate?
        let max: LocalDate?
        let error: String?
    }

    struct TimePicker: Decodable, Equatable {
        let label: String
        var value: LocalTime?
        let error: String?
    }

    struct Select: Decodable, Equatable {
        let label: String
        let options: [String]
        var selected: Int?
        let error: String?
    }

    struct MultiSelect: Decodable, Equatable {
        let label: String
        let options: [String]
        /// In the order of the options.
        var selected: [Int]
        let error: String?
    }

    enum FieldKind: String, Decodable { case text, name, email, phone, address, number }
    enum TextStyle: String, Decodable { case title, headline, body, caption }
    enum ButtonStyle: String, Decodable { case standard, primary, destructive }
    enum Transition: String, Decodable { case fade, slide, scale }
    enum Gap: String, Decodable { case none, small, standard, large }
    enum Align: String, Decodable { case start, center, end }
    enum ImageSize: Equatable { case small, medium, wide(width: Int, height: Int) }
    enum IconName: String, Decodable { 
        case add, cart, collapse, delete, edit, expand, filter, list, note, search, settings, star
    }
}

extension Widget: Decodable {
    private enum Keys: String, CodingKey {
        case type, value, style, label, icon, disabled, name, deletable, selected, title
        case gap, align, source, size, on, message, close, press, columns, actions, open, badge
        case url, width, height, input, transition
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "plugin":
            self = try .plugin(
                name: c.decode(String.self, forKey: .name),
                input: c.decode(String.self, forKey: .input))
        case "text":
            self = try .text(
                value: c.decode(String.self, forKey: .value),
                style: c.decode(TextStyle.self, forKey: .style))
        case "dateText":
            self = try .dateText(
                value: c.decode(LocalDate.self, forKey: .value),
                style: c.decode(TextStyle.self, forKey: .style))
        case "timeText":
            self = try .timeText(
                value: c.decode(LocalTime.self, forKey: .value),
                style: c.decode(TextStyle.self, forKey: .style))
        case "button":
            self = try .button(
                label: c.decode(String.self, forKey: .label),
                icon: c.decodeIfPresent(IconName.self, forKey: .icon),
                style: c.decode(ButtonStyle.self, forKey: .style),
                disabled: c.decode(Bool.self, forKey: .disabled))
        case "textField": self = try .textField(TextField(from: decoder))
        case "icon":
            self = try .icon(
                name: c.decode(IconName.self, forKey: .name),
                label: c.decode(String.self, forKey: .label))
        case "row":
            self = try .row(
                gap: c.decode(Gap.self, forKey: .gap),
                align: c.decode(Align.self, forKey: .align))
        case "column":
            self = try .column(
                gap: c.decode(Gap.self, forKey: .gap),
                align: c.decode(Align.self, forKey: .align))
        case "list":
            self = try .list(
                deletable: c.decode(Bool.self, forKey: .deletable),
                actions: c.decode([RowAction].self, forKey: .actions))
        case "tabs": self = try .tabs(selected: c.decode(Int.self, forKey: .selected))
        case "tab":
            self = try .tab(
                title: c.decode(String.self, forKey: .title),
                icon: c.decode(IconName.self, forKey: .icon),
                badge: c.decode(Int.self, forKey: .badge))
        case "navigation": self = .navigation
        case "screen": self = try .screen(title: c.decode(String.self, forKey: .title))
        case "toolbar": self = .toolbar
        case "search":
            self = try .search(
                label: c.decode(String.self, forKey: .label),
                value: c.decode(String.self, forKey: .value))
        case "image":
            self = try .image(
                source: c.decode(String.self, forKey: .source),
                label: c.decode(String.self, forKey: .label),
                size: c.decode(ImageSize.self, forKey: .size))
        case "video":
            self = try .video(
                url: c.decode(String.self, forKey: .url),
                label: c.decode(String.self, forKey: .label),
                width: c.decode(Int.self, forKey: .width),
                height: c.decode(Int.self, forKey: .height))
        case "toggle":
            self = try .toggle(
                label: c.decode(String.self, forKey: .label),
                on: c.decode(Bool.self, forKey: .on))
        case "checkbox":
            self = try .checkbox(
                label: c.decode(String.self, forKey: .label),
                on: c.decode(Bool.self, forKey: .on))
        case "stepper": self = try .stepper(Stepper(from: decoder))
        case "datePicker": self = try .datePicker(DatePicker(from: decoder))
        case "dateRangePicker":
            self = try .dateRangePicker(DateRangePicker(from: decoder))
        case "timePicker": self = try .timePicker(TimePicker(from: decoder))
        case "select": self = try .select(Select(from: decoder))
        case "multiSelect": self = try .multiSelect(MultiSelect(from: decoder))
        case "card": self = try .card(press: c.decodeIfPresent(String.self, forKey: .press))
        case "accordion": self = .accordion
        case "section":
            self = try .section(
                title: c.decode(String.self, forKey: .title),
                open: c.decode(Bool.self, forKey: .open))
        case "grid":
            self = try .grid(
                columns: c.decode(Int.self, forKey: .columns),
                gap: c.decode(Gap.self, forKey: .gap))
        case "cell": self = try .cell(columns: c.decode(Int.self, forKey: .columns))
        case "animated":
            self = try .animated(transition: c.decode(Transition.self, forKey: .transition))
        case "sheet": self = .sheet
        case "alert":
            self = try .alert(
                title: c.decode(String.self, forKey: .title),
                message: c.decode(String.self, forKey: .message),
                close: c.decode(String.self, forKey: .close))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown widget \(type)")
        }
    }
}

extension Widget.ImageSize: Decodable {
    private enum Keys: String, CodingKey { case type, width, height }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "small": self = .small
        case "medium": self = .medium
        case "wide":
            self = try .wide(
                width: c.decode(Int.self, forKey: .width),
                height: c.decode(Int.self, forKey: .height))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown image size \(type)")
        }
    }
}

struct WireNode: Decodable {
    let id: NodeID
    let widget: Widget
    let fill: Bool
    let children: [WireNode]
}

enum Patch: Decodable {
    case root(WireNode)
    case update(id: NodeID, widget: Widget, fill: Bool)
    case insert(parent: NodeID, before: NodeID?, node: WireNode)
    case move(parent: NodeID, id: NodeID, before: NodeID?)
    case remove(parent: NodeID, id: NodeID)

    private enum Keys: String, CodingKey { case op, id, parent, before, node, widget, fill }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let op = try c.decode(String.self, forKey: .op)
        switch op {
        case "root": self = try .root(c.decode(WireNode.self, forKey: .node))
        case "update":
            self = try .update(
                id: c.decode(NodeID.self, forKey: .id),
                widget: c.decode(Widget.self, forKey: .widget),
                fill: c.decode(Bool.self, forKey: .fill))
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

extension Effect: Decodable {
    private enum Keys: String, CodingKey {
        case type, key, value, text, action, name, migrations, statements, input
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "http": self = try .http(HTTPRequest(from: decoder))
        case "storageRead": self = try .storageRead(key: c.decode(String.self, forKey: .key))
        case "storageWrite":
            self = try .storageWrite(
                key: c.decode(String.self, forKey: .key),
                value: c.decode(Data.self, forKey: .value))
        case "storageDelete": self = try .storageDelete(key: c.decode(String.self, forKey: .key))
        case "storageKeys": self = .storageKeys
        case "secureRead": self = try .secureRead(key: c.decode(String.self, forKey: .key))
        case "secureWrite":
            self = try .secureWrite(
                key: c.decode(String.self, forKey: .key),
                value: c.decode(Data.self, forKey: .value))
        case "secureDelete": self = try .secureDelete(key: c.decode(String.self, forKey: .key))
        case "database":
            self = try .database(
                name: c.decode(String.self, forKey: .name),
                migrations: c.decode([String].self, forKey: .migrations),
                statements: c.decode([SQLStatement].self, forKey: .statements))
        case "now": self = .now
        case "plugin":
            self = try .plugin(
                name: c.decode(String.self, forKey: .name),
                input: c.decode(String.self, forKey: .input))
        case "message":
            self = try .message(
                text: c.decode(String.self, forKey: .text),
                action: c.decodeIfPresent(String.self, forKey: .action))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown effect \(type)")
        }
    }
}

/// `"null"`, or an object with the type as its only key.
extension SQLValue: Codable {
    private enum Keys: String, CodingKey { case integer, real, text, blob }

    public init(from decoder: any Decoder) throws {
        guard let c = try? decoder.container(keyedBy: Keys.self) else {
            let text = try decoder.singleValueContainer().decode(String.self)
            guard text == "null" else {
                throw DecodingError.dataCorrupted(
                    .init(codingPath: decoder.codingPath, debugDescription: "unknown value"))
            }
            self = .null
            return
        }
        switch c.allKeys.first {
        case .integer: self = try .integer(c.decode(Int64.self, forKey: .integer))
        case .real: self = try .real(c.decode(Double.self, forKey: .real))
        case .text: self = try .text(c.decode(String.self, forKey: .text))
        case .blob: self = try .blob(c.decode(Data.self, forKey: .blob))
        case nil:
            throw DecodingError.dataCorrupted(
                .init(codingPath: decoder.codingPath, debugDescription: "unknown value"))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        if self == .null {
            var c = encoder.singleValueContainer()
            return try c.encode("null")
        }
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .null: break
        case .integer(let value): try c.encode(value, forKey: .integer)
        case .real(let value): try c.encode(value, forKey: .real)
        case .text(let value): try c.encode(value, forKey: .text)
        case .blob(let value): try c.encode(value, forKey: .blob)
        }
    }
}

struct EffectRequest: Decodable {
    let id: UInt64
    let effect: Effect
}

struct EffectResponse: Encodable {
    let id: UInt64
    let result: EffectResult
}

extension EffectResult: Encodable {
    private enum Keys: String, CodingKey {
        case type, status, headers, body, value, keys, date, time, pressed, reason, message, output
        case results
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .response(let status, let headers, let body):
            try c.encode("response", forKey: .type)
            try c.encode(status, forKey: .status)
            try c.encode(headers, forKey: .headers)
            try c.encode(body, forKey: .body)
        case .value(let value):
            try c.encode("value", forKey: .type)
            try c.encode(value, forKey: .value)
        case .keys(let keys):
            try c.encode("keys", forKey: .type)
            try c.encode(keys, forKey: .keys)
        case .now(let date, let time):
            try c.encode("now", forKey: .type)
            try c.encode(date, forKey: .date)
            try c.encode(time, forKey: .time)
        case .message(let pressed):
            try c.encode("message", forKey: .type)
            try c.encode(pressed, forKey: .pressed)
        case .rows(let results):
            try c.encode("rows", forKey: .type)
            try c.encode(results, forKey: .results)
        case .plugin(let output):
            try c.encode("plugin", forKey: .type)
            try c.encode(output, forKey: .output)
        case .failed(let reason, let message):
            try c.encode("failed", forKey: .type)
            try c.encode(reason, forKey: .reason)
            try c.encode(message, forKey: .message)
        }
    }
}

struct Reply: Decodable {
    let patches: [Patch]
    let effects: [EffectRequest]
    let error: String?
    let theme: Theme?
}

/// The look that the app wants. Rust chose colors that can be read.
struct Theme: Decodable, Equatable {
    let accent: Accent?
    let buttons: Corners

    struct Accent: Decodable, Equatable {
        /// Behind the label of a primary button.
        let fill: RGB
        let onFill: RGB
        /// Text in light and in dark mode.
        let light: RGB
        let dark: RGB
    }

    enum Corners: String, Decodable { case platform, square, rounded, round }
}

/// A color as the number `0xRRGGBB`.
typealias RGB = UInt32

struct UIEvent: Encodable {
    let node: NodeID
    let action: Action

    enum Action: Encodable {
        case press
        case change(text: String)
        case select(index: Int)
        case back(depth: Int)
        case delete(row: NodeID)
        case rowAction(row: NodeID, index: Int)
        case resize(width: Int)
        case toggle(on: Bool)
        case step(value: Int)
        case pickDate(date: LocalDate)
        case pickDates(first: LocalDate, last: LocalDate)
        case pickTime(time: LocalTime)
        case close
        case phase(foreground: Bool)
        case online(Bool)
        case link(url: String)
        case background(name: String)
        case backgroundEnded(name: String)
        case plugin(output: String)

        private enum Keys: String, CodingKey {
            case type, text, index, depth, row, width, on, value, date, first, last, time, output
            case foreground, online, url, name
        }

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
            case .rowAction(let row, let index):
                try c.encode("rowAction", forKey: .type)
                try c.encode(row, forKey: .row)
                try c.encode(index, forKey: .index)
            case .resize(let width):
                try c.encode("resize", forKey: .type)
                try c.encode(width, forKey: .width)
            case .toggle(let on):
                try c.encode("toggle", forKey: .type)
                try c.encode(on, forKey: .on)
            case .step(let value):
                try c.encode("step", forKey: .type)
                try c.encode(value, forKey: .value)
            case .pickDate(let date):
                try c.encode("pickDate", forKey: .type)
                try c.encode(date, forKey: .date)
            case .pickDates(let first, let last):
                try c.encode("pickDates", forKey: .type)
                try c.encode(first, forKey: .first)
                try c.encode(last, forKey: .last)
            case .pickTime(let time):
                try c.encode("pickTime", forKey: .type)
                try c.encode(time, forKey: .time)
            case .close:
                try c.encode("close", forKey: .type)
            case .phase(let foreground):
                try c.encode("phase", forKey: .type)
                try c.encode(foreground, forKey: .foreground)
            case .online(let online):
                try c.encode("online", forKey: .type)
                try c.encode(online, forKey: .online)
            case .link(let url):
                try c.encode("link", forKey: .type)
                try c.encode(url, forKey: .url)
            case .background(let name):
                try c.encode("background", forKey: .type)
                try c.encode(name, forKey: .name)
            case .backgroundEnded(let name):
                try c.encode("backgroundEnded", forKey: .type)
                try c.encode(name, forKey: .name)
            case .plugin(let output):
                try c.encode("plugin", forKey: .type)
                try c.encode(output, forKey: .output)
            }
        }
    }
}
