import SwiftUI

extension EnvironmentValues {
    /// Whether the node is a row of a form, and not one of the things between the rows.
    @Entry var isInForm = false
    /// Whether the node is the small text below a section of a form.
    @Entry var isInFooter = false
    /// The text field of a form that shows its suggestions, if it has any.
    @Entry var openField: Binding<NodeID?> = .constant(nil)
}

/// A column with fields, as the platform's own form. It scrolls itself.
struct FormView: View {
    let node: UINode
    /// Here and not in the field, because the form scrolls to it.
    @State private var openField: NodeID?
    @Environment(Engine.self) private var engine

    var body: some View {
        ScrollViewReader { scroll in
            form.onChange(of: isSuggesting) {
                guard isSuggesting, let openField else { return }
                // The keyboard would hide the rows below the field.
                withAnimation { scroll.scrollTo(openField, anchor: .top) }
            }
        }
        .environment(\.openField, $openField)
    }

    private var isSuggesting: Bool {
        FormGroup.groups(of: node.children).contains { group in
            group.nodes.contains { !suggestions(of: $0).isEmpty }
        }
    }

    private func suggestions(of field: UINode) -> [String] {
        guard field.id == openField, case .textField(let shown) = field.widget else { return [] }
        return shown.suggestions ?? []
    }

    private var form: some View {
        Form {
            ForEach(FormGroup.groups(of: node.children)) { group in
                Section {
                    rows(group)
                } header: {
                    if let header = group.header { Text(header) }
                } footer: {
                    footer(group)
                }
            }
        }
        .formStyle(.grouped)
        .multilineTextAlignment(.leading)
    }

    @ViewBuilder
    private func rows(_ group: FormGroup) -> some View {
        switch group.kind {
        case .loose:
            // In the footer, because a row would cut the corners of a button or an image.
            EmptyView()
        case .accordion:
            // Each section is a row that opens.
            ForEach(group.nodes) { ChildrenView(node: $0) }
                .environment(\.isInForm, true)
        case .controls:
            ForEach(group.nodes) { control in
                NodeView(node: control)
                // A form cuts off what floats, so these are rows below the field.
                ForEach(Array(suggestions(of: control).enumerated()), id: \.offset) { index, name in
                    Button(name) {
                        openField = nil
                        engine.send(control, .select(index: index))
                    }
                }
            }
            .environment(\.isInForm, true)
        case .days, .texts, .buttons:
            ForEach(group.nodes) { NodeView(node: $0) }
                .environment(\.isInForm, true)
        }
    }

    @ViewBuilder
    private func footer(_ group: FormGroup) -> some View {
        if group.kind == .loose {
            // Laid out as the app says, and without the look of a footer.
            VStack(alignment: .leading, spacing: spacing) {
                ForEach(group.nodes) { NodeView(node: $0) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .font(.body)
            .foregroundStyle(Color.primary)
            .textCase(nil)
            .listRowInsets(EdgeInsets())
        } else if group.error != nil || !group.footer.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                if let error = group.error {
                    Text(error).foregroundStyle(.red)
                }
                ForEach(group.footer) { NodeView(node: $0) }
                    .environment(\.isInFooter, true)
            }
        }
    }

    private var spacing: CGFloat {
        if case .column(let gap, _) = node.widget { gap.points(standard: 8) } else { 8 }
    }
}

/// Children of a column that are one section of a form.
struct FormGroup: Identifiable {
    enum Kind {
        case controls
        /// A first and a last day, which need a header to say what they are for.
        case days
        /// Rows that only say something, such as a total.
        case texts
        case buttons
        case accordion
        /// Everything that is not a row, such as an image or the main button.
        case loose
    }

    let kind: Kind
    var header: String?
    var nodes: [UINode]
    var footer: [UINode] = []

    // Stays the same if something is added after it, so that a field keeps the focus.
    var id: NodeID { nodes[0].id }

    @MainActor var error: String? {
        if kind == .days, case .dateRangePicker(let picker) = nodes[0].widget {
            picker.error
        } else {
            nil
        }
    }

    @MainActor static func groups(of nodes: [UINode]) -> [FormGroup] {
        var groups: [FormGroup] = []
        for (index, node) in nodes.enumerated() {
            if case .column = node.widget, node.isForm {
                groups += Self.groups(of: node.children)
                continue
            }
            let next = nodes.dropFirst(index + 1).first
            if node.heading != nil, next?.formKind == .controls {
                // The header of the next one.
                continue
            }
            if node.isCaption, let last = groups.last, last.kind != .loose {
                groups[groups.count - 1].footer.append(node)
                continue
            }
            let header = index > 0 ? nodes[index - 1].heading : nil
            let kind = node.formKind
            if let last = groups.last, last.kind == kind, last.footer.isEmpty,
                kind == .loose || header == nil, kind != .days, kind != .accordion
            {
                groups[groups.count - 1].nodes.append(node)
            } else if case .dateRangePicker(let picker) = node.widget {
                groups.append(.init(kind: kind, header: picker.label, nodes: [node]))
            } else {
                let header = kind == .controls ? header : nil
                groups.append(.init(kind: kind, header: header, nodes: [node]))
            }
        }
        return groups
    }
}

extension UINode {
    /// Whether the platform would show this as a form: a column with something to fill in.
    /// A number with buttons alone is also on other screens, such as one about a product.
    var isForm: Bool {
        guard case .column = widget else { return false }
        return children.contains { child in
            switch child.widget {
            case .stepper: false
            default: child.formKind == .controls || child.formKind == .days || child.isForm
            }
        }
    }

    fileprivate var formKind: FormGroup.Kind {
        switch widget {
        case .textField, .toggle, .checkbox, .select, .multiSelect, .datePicker, .timePicker,
            .stepper:
            .controls
        case .dateRangePicker: .days
        case .accordion: .accordion
        case .button(_, _, let style, _) where style != .primary: .buttons
        case .row where children.allSatisfy(\.isText): .texts
        default: .loose
        }
    }

    fileprivate var heading: String? {
        switch widget {
        case .text(let value, .title), .text(let value, .headline): value
        default: nil
        }
    }

    private var isText: Bool {
        switch widget {
        case .text, .dateText, .timeText: true
        default: false
        }
    }

    fileprivate var isCaption: Bool {
        switch widget {
        case .text(_, .caption), .dateText(_, .caption), .timeText(_, .caption): true
        case .row: !children.isEmpty && children.allSatisfy(\.isCaption)
        // While it shows nothing, it stays in the footer, so that the sections don't move.
        case .animated: children.allSatisfy(\.isCaption)
        default: false
        }
    }
}
