import Testing

@testable import EveryrustUI

@MainActor
struct FormTests {
    private func column(_ widgets: Widget...) -> UINode {
        column(widgets.enumerated().map { node(UInt64($0) + 1, $1) })
    }

    private func column(_ children: [UINode]) -> UINode {
        UINode(
            id: 0, widget: .column(gap: .standard, align: .start), fill: false, children: children)
    }

    private func node(_ id: NodeID, _ widget: Widget, _ children: [UINode] = []) -> UINode {
        UINode(id: id, widget: widget, fill: false, children: children)
    }

    private let field = Widget.textField(
        .init(label: "Name", value: "", multiline: false, kind: .name, error: nil, suggestions: nil))
    private let trip = Widget.dateRangePicker(
        .init(
            label: "Trip", names: ["First day", "Last day"], value: nil, min: nil, max: nil,
            error: "Choose the days"))
    private let toggle = Widget.toggle(label: "Gift", on: false)
    private let send = Widget.button(label: "Send", icon: nil, style: .primary, disabled: false)
    private let reset = Widget.button(
        label: "Reset", icon: nil, style: .destructive, disabled: false)

    @Test func onlyAColumnWithSomethingToFillInIsAForm() {
        #expect(column(field).isForm)
        #expect(column([column(toggle)]).isForm)
        #expect(!column(.text(value: "Hello", style: .body), send, reset).isForm)
        #expect(!node(1, .row(gap: .standard, align: .center), [node(2, field)]).isForm)
    }

    @Test func controlsNextToEachOtherAreOneSection() {
        let groups = FormGroup.groups(of: column(field, toggle, send, reset).children)
        #expect(groups.map(\.kind) == [.controls, .loose, .buttons])
        #expect(groups.map(\.id) == [1, 3, 4])
    }

    @Test func aHeadlineIsTheHeaderAndACaptionTheFooter() {
        let groups = FormGroup.groups(
            of: column(
                field, .text(value: "Present", style: .headline), toggle,
                .text(value: "We wrap it", style: .caption)
            ).children)
        #expect(groups.map(\.kind) == [.controls, .controls])
        #expect(groups.map(\.header) == [nil, "Present"])
        #expect(groups[1].footer.map(\.id) == [4])
    }

    @Test func daysHaveTheirOwnSection() {
        let groups = FormGroup.groups(of: column(field, trip, toggle).children)
        #expect(groups.map(\.kind) == [.controls, .days, .controls])
        #expect(groups[1].header == "Trip")
        #expect(groups[1].error == "Choose the days")
    }

    @Test func nothingIsLost() {
        let heading = Widget.text(value: "Alone", style: .headline)
        let nodes = [
            node(1, heading), node(2, .image(source: "a", label: "", size: .small)),
            column([node(3, field), node(4, send)]), node(5, heading),
        ]
        let groups = FormGroup.groups(of: nodes)
        #expect(groups.flatMap(\.nodes).map(\.id) == [1, 2, 3, 4, 5])
    }
}
