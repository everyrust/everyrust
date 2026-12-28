import Foundation
import Testing

@testable import EveryrustUI

/// Replies with fixtures that the Rust tests in `everyrust_ui/tests/contract.rs`
/// hold up to date.
@MainActor
private final class FixtureTransport: Transport {
    var events: [Data] = []
    var reply = "change"

    func start() -> Data { fixture("start") }

    func dispatch(_ event: Data) -> Data {
        events.append(event)
        return reply.hasPrefix("{") ? Data(reply.utf8) : fixture(reply)
    }

    func resolve(_ response: Data) -> Data { dispatch(response) }
}

func fixture(_ name: String) -> Data {
    let url = Bundle.module.url(
        forResource: name, withExtension: "json", subdirectory: "Fixtures")!
    return try! Data(contentsOf: url)
}

extension UINode {
    fileprivate func first(where match: (Widget) -> Bool) -> UINode? {
        if match(widget) { return self }
        for child in children {
            if let found = child.first(where: match) { return found }
        }
        return nil
    }

    fileprivate var texts: [String] {
        if case .text(let value, _) = widget { return [value] }
        return children.flatMap(\.texts)
    }
}

@MainActor
struct EngineTests {
    private let transport = FixtureTransport()

    private func list(_ engine: Engine) -> UINode {
        engine.root!.first { if case .list = $0 { true } else { false } }!
    }

    @Test func showsTheFirstScreen() {
        let engine = Engine(transport: transport)
        #expect(engine.failure == nil)
        #expect(engine.root?.widget == .tabs(selected: 0))
        #expect(list(engine).texts == ["a", "b", "c", "old"])
        let field = engine.root!.first { if case .textField = $0 { true } else { false } }
        #expect(
            field?.widget
                == .textField(
                    .init(
                        label: "Name", value: "Ünï \"quoted\"\n", multiline: true, kind: .text,
                        error: nil, suggestions: nil)))
    }

    @Test func appliesEveryKindOfPatchAndKeepsNodes() throws {
        let engine = Engine(transport: transport)
        let list = list(engine)
        let a = list.children[0]

        engine.send(engine.root!, .press)

        #expect(engine.failure == nil)
        #expect(list.texts == ["b", "c", "a", "new"])
        #expect(list.children[2] === a)
        #expect(engine.root!.first { $0 == .text(value: "After", style: .title) } != nil)
    }

    @Test func keepsTheThemeOfTheStart() {
        let engine = Engine(transport: transport)
        engine.send(engine.root!, .press)
        #expect(engine.theme?.buttons == .square)
        #expect(engine.theme?.accent?.fill == 0x3A56C5)
        #expect(engine.theme?.accent?.onFill == 0xFFFFFF)
    }

    @Test func readsAndUpdatesTheLayout() throws {
        let engine = Engine(transport: transport)
        let price = try #require(
            engine.root!.first { $0 == .row(gap: .small, align: .end) })
        let form = try #require(
            engine.root!.first { $0 == .column(gap: .none, align: .center) })
        #expect(form.fill)
        #expect(!price.fill)

        engine.send(engine.root!, .press)

        #expect(form.widget == .column(gap: .large, align: .center))
        #expect(price.fill)
        #expect(price.children.map(\.fill) == [true, false])
    }

    @Test func readsImagesTogglesSheetsAndAlerts() {
        let engine = Engine(transport: transport)
        func has(_ widget: Widget) -> Bool { engine.root!.first { $0 == widget } != nil }
        #expect(
            has(
                .image(
                    source: "https://example.com/a.png", label: "Apples",
                    size: .wide(width: 16, height: 9))))
        #expect(has(.image(source: "data:image/gif;base64,R0lG", label: "", size: .small)))
        #expect(
            has(
                .video(
                    url: "https://example.com/a.mp4", label: "How to brew", width: 16, height: 9)))
        #expect(has(.toggle(label: "Gift", on: false)))
        #expect(has(.checkbox(label: "Agree", on: false)))
        #expect(
            has(.stepper(.init(label: "Guests", value: 2, min: 1, max: 8, compact: false))))
        #expect(has(.stepper(.init(label: "Packs", value: 1, min: 1, max: 9, compact: true))))
        #expect(
            has(
                .select(
                    .init(
                        label: "Size", options: ["S", "L"], selected: nil, error: "Choose a size")))
        )
        #expect(has(.list(deletable: true, actions: [.init(label: "Star", icon: .star)])))
        #expect(
            has(
                .multiSelect(
                    .init(
                        label: "Extras", options: ["Milk", "Sugar"], selected: [],
                        error: "Choose an extra"))))
        func town(_ suggestions: [String]) -> Widget {
            .textField(
                .init(
                    label: "Town", value: "P", multiline: false, kind: .text, error: nil,
                    suggestions: suggestions))
        }
        #expect(has(town([])))
        #expect(has(.grid(columns: 2, gap: .small)))
        #expect(has(.card(press: nil)))
        #expect(has(.card(press: "Open tea")))
        #expect(has(.cell(columns: 2)))
        #expect(has(.animated(transition: .slide)))
        #expect(has(.tab(title: "Icons", icon: .settings, badge: 0)))
        #expect(has(.icon(name: .cart, label: "Cart")))
        #expect(has(.icon(name: .filter, label: "Filter")))
        #expect(has(.section(title: "Delivery", open: true)))
        #expect(has(.section(title: "Returns", open: false)))
        #expect(has(.search(label: "Find", value: "")))
        func day(_ day: Int) -> LocalDate { .init(year: 2026, month: 12, day: day) }
        func picker(_ value: LocalDate?, _ error: String?) -> Widget {
            .datePicker(
                .init(label: "Day", value: value, min: day(2), max: day(30), error: error))
        }
        #expect(has(picker(nil, "Choose a day")))
        func stay(_ value: Widget.DateRangePicker.Days?, _ error: String?) -> Widget {
            .dateRangePicker(
                .init(
                    label: "Stay", names: ["Arrival", "Departure"], value: value, min: day(2),
                    max: day(30), error: error))
        }
        #expect(has(stay(nil, "Choose your days")))
        #expect(
            has(
                .datePicker(
                    .init(label: "Birthday", value: day(1), min: nil, max: nil, error: nil))))
        #expect(has(.timePicker(.init(label: "Time", value: nil, error: "Choose a time"))))
        #expect(has(.dateText(value: day(1), style: .caption)))
        #expect(has(.timeText(value: .init(hour: 14, minute: 30), style: .body)))
        #expect(!has(.sheet))

        engine.send(engine.root!, .press)

        #expect(has(.search(label: "Find", value: "b")))
        #expect(has(picker(day(24), nil)))
        #expect(has(stay(.init(first: day(24), last: day(26)), nil)))
        #expect(
            has(.timePicker(.init(label: "Time", value: .init(hour: 9, minute: 5), error: nil))))
        #expect(has(.dateText(value: day(24), style: .caption)))
        #expect(has(.tab(title: "Icons", icon: .settings, badge: 3)))
        #expect(has(.toggle(label: "Gift", on: true)))
        #expect(has(.checkbox(label: "Agree", on: true)))
        #expect(
            has(.select(.init(label: "Size", options: ["S", "L"], selected: 1, error: nil))))
        #expect(
            has(
                .multiSelect(
                    .init(
                        label: "Extras", options: ["Milk", "Sugar"], selected: [0, 1], error: nil)))
        )
        #expect(has(town(["Paro", "Punakha"])))
        #expect(has(.grid(columns: 3, gap: .small)))
        #expect(has(.sheet))
        #expect(has(.alert(title: "Delete it?", message: "For ever.", close: "Keep")))
    }

    @Test func loadsAnImageThatIsAPartOfTheApp() async {
        let pixel =
            "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
        #expect(await ImageLoader.shared.image(pixel)?.image.width == 1)
        #expect(await ImageLoader.shared.image("data:image/png;base64,AAAA") == nil)
        #expect(await ImageLoader.shared.image("not a url") == nil)
    }

    @Test func datesAndTimesSurviveTheTripToThePicker() {
        for day in 1...28 {
            for month in 1...12 {
                let date = LocalDate(year: 2026, month: month, day: day)
                #expect(LocalDate(date.date) == date)
            }
        }
        for hour in 0..<24 {
            let time = LocalTime(hour: hour, minute: 59)
            #expect(LocalTime(time.date) == time)
        }
    }

    @Test func aRejectedEventIsNotAFailure() {
        let engine = Engine(transport: transport)
        transport.reply = #"{"patches":[],"effects":[],"error":"node 7 is not in the UI tree"}"#
        engine.send(engine.root!, .press)
        #expect(engine.failure == nil)
    }

    @Test func aPatchForAnUnknownNodeIsAFailure() {
        let engine = Engine(transport: transport)
        transport.reply = #"{"patches":[{"op":"remove","parent":999,"id":1}],"effects":[],"error":null}"#
        engine.send(engine.root!, .press)
        #expect(engine.failure != nil)
    }

    @Test func eventsMatchTheFixtureThatRustReads() throws {
        let actions: [UIEvent.Action] = [
            .press, .change(text: "ü"), .select(index: 2), .back(depth: 1), .delete(row: 9),
            .rowAction(row: 9, index: 1),
            .resize(width: 834), .toggle(on: true), .step(value: 3),
            .pickDate(date: .init(year: 2026, month: 12, day: 24)),
            .pickTime(time: .init(hour: 9, minute: 5)),
            .pickDates(
                first: .init(year: 2026, month: 12, day: 24),
                last: .init(year: 2026, month: 12, day: 26)), .close,
            .phase(foreground: false), .online(false),
            .link(url: "https://example.com/a?b=c"), .background(name: "refresh"),
            .backgroundEnded(name: "refresh"),
        ]
        let json = try JSONEncoder().encode(actions.map { UIEvent(node: 7, action: $0) })
        let actual = try JSONSerialization.jsonObject(with: json) as! NSArray
        let expected = try JSONSerialization.jsonObject(with: fixture("events")) as! NSArray
        #expect(actual == expected)
    }
}

/// Filters a list of 10,000 rows and then clears the filter.
@MainActor
struct LongListTests {
    private final class ListTransport: Transport {
        var replies: [String]
        init(_ replies: [String]) { self.replies = replies }
        func start() -> Data { Data(replies.removeFirst().utf8) }
        func dispatch(_ event: Data) -> Data { start() }
        func resolve(_ response: Data) -> Data { start() }
    }

    private func row(_ id: Int) -> String {
        #"{"id":\#(id),"widget":{"type":"text","value":"\#(id)","style":"body"},"fill":false,"children":[]}"#
    }

    private func reply(_ patches: [String]) -> String {
        #"{"patches":[\#(patches.joined(separator: ","))],"effects":[],"error":null}"#
    }

    @Test func filtersQuickly() {
        let ids = Array(2...10_001)
        let hidden = ids.filter { !String($0).contains("1") }
        let removes = hidden.map { #"{"op":"remove","parent":1,"id":\#($0)}"# }
        // From last to first, as Rust sends them.
        let inserts = hidden.reversed().map { id in
            let before = id == 10_001 ? "null" : String(id + 1)
            return #"{"op":"insert","parent":1,"before":\#(before),"node":\#(row(id))}"#
        }
        let rows = ids.map(row).joined(separator: ",")
        let root = #"{"id":1,"widget":{"type":"list","deletable":false,"actions":[]},"fill":false,"children":[\#(rows)]}"#
        let engine = Engine(
            transport: ListTransport([
                reply([#"{"op":"root","node":\#(root)}"#]), reply(removes), reply(inserts),
            ]))
        let list = engine.root!

        let clock = ContinuousClock()
        let filter = clock.measure { engine.send(list, .press) }
        #expect(list.children.map { Int($0.id) } == ids.filter { !hidden.contains($0) })
        let clear = clock.measure { engine.send(list, .press) }
        #expect(list.children.map { Int($0.id) } == ids)
        #expect(engine.failure == nil)
        print("TIMING filter \(filter), clear \(clear)")
    }
}
