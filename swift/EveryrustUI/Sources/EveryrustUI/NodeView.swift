import Network
import SwiftUI

/// Draws the UI of an ``Engine``.
public struct EngineView: View {
    private let engine: Engine
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.scenePhase) private var scenePhase

    public init(engine: Engine) {
        self.engine = engine
    }

    public var body: some View {
        if let failure = engine.failure {
            ContentUnavailableView(
                "The app stopped", systemImage: "exclamationmark.triangle",
                description: Text(failure))
        } else if let root = engine.root {
            NodeView(node: root)
                .environment(engine)
                .tint(tint)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.width + $0.safeAreaInsets.leading + $0.safeAreaInsets.trailing
                } action: {
                    engine.resize(width: $0)
                }
                .modifier(MessageModifier(engine: engine))
                .onChange(of: scenePhase, initial: true) { engine.change(to: scenePhase) }
                .task {
                    // It says what is there now, and then each change.
                    for await path in NWPathMonitor() {
                        engine.change(online: path.status == .satisfied)
                    }
                }
                // Those of a scheme of the app, and of its website.
                .onOpenURL { url in
                    #if DEBUG
                        // `DevConnect` is for these.
                        if DevServer.isLink(url) { return }
                    #endif
                    engine.open(url)
                }
        }
    }

    private var tint: Color? {
        engine.theme?.accent.map { Color(rgb: colorScheme == .dark ? $0.dark : $0.light) }
    }
}

extension Color {
    fileprivate init(rgb: RGB) {
        func channel(_ shift: UInt32) -> Double { Double(rgb >> shift & 0xFF) / 255 }
        self.init(red: channel(16), green: channel(8), blue: channel(0))
    }
}

extension Theme.Corners {
    fileprivate var shape: ButtonBorderShape {
        switch self {
        case .platform: .automatic
        case .square: .roundedRectangle(radius: 0)
        case .rounded: .roundedRectangle(radius: 8)
        case .round: .capsule
        }
    }
}

extension EnvironmentValues {
    @Entry fileprivate var isInRow = false
    @Entry fileprivate var isInToolbar = false
    @Entry fileprivate var isInGrid = false
}

struct NodeView: View {
    let node: UINode
    @Environment(Engine.self) private var engine
    @Environment(\.multilineTextAlignment) private var textAlignment
    @Environment(\.isInForm) private var isInForm
    @Environment(\.isInFooter) private var isInFooter

    var body: some View {
        content.frame(maxWidth: node.fill ? .infinity : nil, alignment: alignment)
    }

    /// Where the content is, if it is narrower than the node.
    private var alignment: Alignment {
        switch node.widget {
        case .row: .leading
        case .column(_, let align): Alignment(horizontal: align.horizontal, vertical: .center)
        default:
            switch textAlignment {
            case .leading: .leading
            case .center: .center
            case .trailing: .trailing
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        switch node.widget {
        case .text(let value, let style):
            styledText(Text(value), style)
        case .dateText(let value, let style):
            styledText(Text(value.date, format: Date.FormatStyle(date: .abbreviated, time: .omitted)), style)
        case .timeText(let value, let style):
            styledText(Text(value.date, format: Date.FormatStyle(date: .omitted, time: .shortened)), style)
        case .button(let label, let icon, let style, let disabled):
            ButtonNodeView(node: node, label: label, icon: icon, style: style)
                .disabled(disabled)
        case .textField(let field):
            TextFieldNodeView(node: node, field: field)
        case .icon(let name, let label):
            Image(systemName: name.symbol)
                .accessibilityLabel(label)
                .accessibilityHidden(label.isEmpty)
        case .row(let gap, let align):
            HStack(alignment: align.vertical, spacing: gap.points(standard: 12)) {
                if node.scrollsItself {
                    // What is next to a list scrolls on its own.
                    ForEach(node.children) { child in
                        if child.scrollsItself || child.fill {
                            PaneView(node: child)
                        } else {
                            NodeView(node: child).padding()
                        }
                    }
                } else {
                    ChildrenView(node: node)
                }
            }
                .environment(\.isInRow, true)
        case .column(let gap, let align):
            VStack(alignment: align.horizontal, spacing: gap.points(standard: 8)) {
                if node.scrollsItself {
                    // The screen adds no padding around a list, so do it here for
                    // what is next to the list.
                    ForEach(node.children) { child in
                        NodeView(node: child).padding(child.scrollsItself ? [] : .horizontal)
                    }
                    if node.children.last?.scrollsItself == false {
                        // Room between the last one and the edge or the tab bar.
                        Color.clear.frame(height: 8)
                    }
                } else {
                    ChildrenView(node: node)
                }
            }
            .multilineTextAlignment(align.text)
        case .list(let deletable, let actions):
            ListNodeView(node: node, deletable: deletable, actions: actions)
        case .tabs(let selected):
            TabsNodeView(node: node, selected: selected)
        case .navigation:
            NavigationNodeView(node: node)
        case .screen(let title):
            ScreenNodeView(node: node, title: title)
        case .image(let source, let label, let size):
            ImageNodeView(source: source, label: label, size: size)
        case .video(let url, let label, let width, let height):
            VideoNodeView(url: url, label: label)
                .aspectRatio(CGFloat(width) / CGFloat(height), contentMode: .fit)
        case .plugin(let name, let input):
            engine.plugins.view(name, input) { engine.send(node, .plugin(output: $0)) }
        case .toggle(let label, let on):
            Toggle(label, isOn: toggled(on) { .toggle(label: label, on: $0) })
        case .checkbox(let label, let on):
            Toggle(label, isOn: toggled(on) { .checkbox(label: label, on: $0) })
                // iOS has no checkbox. Its control for this is the switch.
                #if os(macOS)
                    .toggleStyle(.checkbox)
                #endif
        case .stepper(let stepper):
            StepperNodeView(node: node, stepper: stepper)
        case .datePicker(let picker):
            DatePickerNodeView(node: node, picker: picker)
        case .dateRangePicker(let picker):
            DateRangePickerNodeView(node: node, picker: picker)
        case .timePicker(let picker):
            TimePickerNodeView(node: node, picker: picker)
        case .select(let select):
            SelectNodeView(node: node, select: select)
        case .multiSelect(let select):
            MultiSelectNodeView(node: node, select: select)
        case .card(let press):
            CardNodeView(node: node, press: press)
        case .accordion:
            AccordionNodeView(node: node)
        case .section(let title, let open):
            DisclosureGroup(isExpanded: toggled(open) { .section(title: title, open: $0) }) {
                ChildrenView(node: node)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.bottom, isInForm ? 0 : nil)
            } label: {
                Text(title)
                    .font(.headline)
                    // As in a list. `.primary` alone would be a shade of the accent colour.
                    .foregroundStyle(Color.primary)
                    .padding(.vertical, isInForm ? 0 : 12)
            }
        case .grid(let columns, let gap):
            GridLayout(columns: columns, spacing: gap.points(standard: 12)) {
                ForEach(node.children) { child in
                    NodeView(node: child).layoutValue(key: GridSpan.self, value: child.span)
                }
            }
            .environment(\.isInGrid, true)
        case .animated(let transition):
            AnimatedNodeView(node: node, transition: transition)
        case .cell, .tab, .toolbar, .search, .sheet, .alert:
            // Their parents draw these.
            ChildrenView(node: node)
        }
    }

    private func toggled(_ on: Bool, _ widget: @escaping (Bool) -> Widget) -> Binding<Bool> {
        Binding {
            on
        } set: { value in
            guard value != on else { return }
            // Rust assumes that the control shows this until it says otherwise.
            node.widget = widget(value)
            engine.send(node, .toggle(on: value))
        }
    }

    @ViewBuilder
    private func styledText(_ text: Text, _ style: Widget.TextStyle) -> some View {
        switch style {
        case .title: text.font(.title.bold()).accessibilityAddTraits(.isHeader)
        case .headline: text.font(.headline)
        case .body: text
        // The footer has its own font.
        case .caption where isInFooter: text
        case .caption: text.font(.caption).foregroundStyle(.secondary)
        }
    }
}

struct ChildrenView: View {
    let node: UINode

    var body: some View {
        ForEach(node.children) { NodeView(node: $0) }
    }
}

private struct ButtonNodeView: View {
    let node: UINode
    let label: String
    let icon: Widget.IconName?
    let style: Widget.ButtonStyle
    @Environment(Engine.self) private var engine
    @Environment(\.isInRow) private var isInRow
    @Environment(\.isInToolbar) private var isInToolbar
    @Environment(\.isInForm) private var isInForm
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        // Here and not around the whole app, because a sheet doesn't inherit it.
        styled.buttonBorderShape(engine.theme?.buttons.shape ?? .automatic)
    }

    /// A finger needs this much room, also if the label is short.
    private var minSize: CGFloat? {
        style == .primary || isInToolbar || isInForm ? nil : 44
    }

    @ViewBuilder
    private var styled: some View {
        switch style {
        case .primary:
            Group {
                if #available(iOS 26, macOS 26, *) {
                    button().buttonStyle(.glassProminent)
                } else {
                    button().buttonStyle(.borderedProminent)
                }
            }
            .tint(engine.theme?.accent.map { Color(rgb: $0.fill) })
        case .destructive where isInForm:
            // The whole row is the button.
            button(role: .destructive)
        case .destructive:
            button(role: .destructive).buttonStyle(.borderless).foregroundStyle(textColor(.red))
        case .standard where isInRow:
            // Otherwise a tap anywhere on a list row presses every button in it.
            button().buttonStyle(.borderless).foregroundStyle(textColor(.tint))
        case .standard:
            button()
        }
    }

    /// Otherwise a button between the rows of a form has the color of the text there.
    private func textColor(_ color: some ShapeStyle) -> AnyShapeStyle {
        isEnabled ? AnyShapeStyle(color) : AnyShapeStyle(.tertiary)
    }

    @ViewBuilder
    private var labelView: some View {
        if let icon {
            Label(label, systemImage: icon.symbol)
        } else {
            Text(label)
        }
    }

    private func button(role: ButtonRole? = nil) -> some View {
        Button(role: role) {
            engine.send(node, .press)
        } label: {
            if !node.children.isEmpty {
                ChildrenView(node: node)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
                    .multilineTextAlignment(.leading)
                    .foregroundStyle(isEnabled ? Color.primary : Color.secondary)
            } else {
                Group {
                    if style == .primary, isEnabled {
                        // Without a theme it is what the platform has, but said here, because
                        // text around the button can have another colour.
                        labelView.foregroundStyle(
                            engine.theme?.accent.map { Color(rgb: $0.onFill) } ?? .white)
                    } else {
                        // The button's style decides.
                        labelView
                    }
                }
                .frame(maxWidth: node.fill ? .infinity : nil)
                .frame(
                    minWidth: minSize, minHeight: minSize, alignment: isInRow ? .center : .leading
                )
                .contentShape(.rect)
            }
        }
        .accessibilityLabel(label)
    }
}

private struct TextFieldNodeView: View {
    let node: UINode
    let field: Widget.TextField
    @Environment(Engine.self) private var engine
    @FocusState private var isFocused: Bool
    /// Whether the suggestions are shown, if there are any.
    @State private var isOpen = false
    @Environment(\.isInForm) private var isInForm
    @Environment(\.openField) private var openField

    var body: some View {
        if isInForm {
            // The form shows the suggestions.
            row
        } else {
            standalone
        }
    }

    /// The label is where those of menus and date pickers are, and the text where their values
    /// are. Text with several lines needs the whole width.
    private var row: some View {
        VStack(alignment: .leading, spacing: 4) {
            if field.multiline {
                // Smaller than the text, because it is right above it.
                Text(field.label)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                input.lineLimit(3...)
                    .focused($isFocused)
                    .accessibilityLabel(field.label)
            } else {
                LabeledContent {
                    input
                        .multilineTextAlignment(.trailing)
                        .focused($isFocused)
                        .accessibilityLabel(field.label)
                } label: {
                    Text(field.label).accessibilityHidden(true)
                }
            }
            if let error = field.error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .contentShape(.rect)
        .onTapGesture { isFocused = true }
        .onChange(of: isFocused) { open(isFocused) }
    }

    private func open(_ open: Bool) {
        isOpen = open
        if open {
            openField.wrappedValue = node.id
        } else if openField.wrappedValue == node.id {
            openField.wrappedValue = nil
        }
    }

    private var standalone: some View {
        VStack(alignment: .leading, spacing: 4) {
            // A placeholder would go away with the first letter.
            Text(field.label)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .onTapGesture { isFocused = true }
                .accessibilityHidden(true)
            input
                .textFieldStyle(.roundedBorder)
                .focused($isFocused)
                .accessibilityLabel(field.label)
                .overlay {
                    if field.error != nil {
                        RoundedRectangle(cornerRadius: 6)
                            .stroke(.red)
                            .allowsHitTesting(false)
                    }
                }
            if let error = field.error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .multilineTextAlignment(.leading)
        .onChange(of: isFocused) { isOpen = isFocused }
        .anchorPreference(key: Suggestions.Key.self, value: .bounds) { bounds in
            guard isOpen, let options = field.suggestions, !options.isEmpty else { return nil }
            return Suggestions(label: field.label, options: options, field: bounds) { index in
                isOpen = false
                engine.send(node, .select(index: index))
            }
        }
    }

    private var input: some View {
        TextField(
            field.label, text: text, prompt: Text(verbatim: ""),
            axis: field.multiline ? .vertical : .horizontal
        )
        .autocorrectionDisabled(
            field.kind == .name || field.kind == .email || field.suggestions != nil)
        #if os(iOS)
            .keyboardType(field.kind.keyboard)
            .textContentType(field.kind.content)
            .textInputAutocapitalization(field.kind.capitals)
        #endif
    }

    private var text: Binding<String> {
        Binding {
            field.value
        } set: { text in
            // Not `field`: SwiftUI can call this twice before it draws again, and the old
            // suggestions would replace the new ones.
            guard case .textField(var shown) = node.widget, text != shown.value else { return }
            // Rust assumes that the field shows this until it says otherwise.
            shown.value = text
            open(true)
            node.widget = .textField(shown)
            engine.send(node, .change(text: text))
        }
    }
}

/// What a text field suggests. Its screen draws it, in front of everything else.
private struct Suggestions {
    let label: String
    let options: [String]
    let field: Anchor<CGRect>
    let choose: (Int) -> Void

    struct Key: PreferenceKey {
        static var defaultValue: Suggestions? { nil }
        static func reduce(value: inout Suggestions?, nextValue: () -> Suggestions?) {
            value = value ?? nextValue()
        }
    }
}

/// A list below the field, or above it if the keyboard leaves no room.
private struct SuggestionsView: View {
    let suggestions: Suggestions

    private static let gap: CGFloat = 4

    var body: some View {
        GeometryReader { screen in
            let field = screen[suggestions.field]
            let above = field.minY - Self.gap
            let below = screen.size.height - field.maxY - Self.gap
            let isAbove = below < 140 && above > below
            list
                .frame(maxHeight: 240, alignment: isAbove ? .bottom : .top)
                .frame(
                    width: field.width, height: max(0, isAbove ? above : below),
                    alignment: isAbove ? .bottom : .top
                )
                .offset(x: field.minX, y: isAbove ? 0 : field.maxY + Self.gap)
        }
    }

    private var list: some View {
        ViewThatFits(in: .vertical) {
            options
            ScrollView { options }
        }
        .background(.regularMaterial, in: .rect(cornerRadius: 12))
        .clipShape(.rect(cornerRadius: 12))
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(suggestions.label)
    }

    private var options: some View {
        VStack(spacing: 0) {
            ForEach(Array(suggestions.options.enumerated()), id: \.offset) { index, option in
                if index > 0 { Divider() }
                Button {
                    suggestions.choose(index)
                } label: {
                    Text(option)
                        .multilineTextAlignment(.leading)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

private struct DatePickerNodeView: View {
    let node: UINode
    let picker: Widget.DatePicker
    @Environment(Engine.self) private var engine

    var body: some View {
        PickerNodeView(
            label: picker.label, error: picker.error, symbol: "calendar",
            components: .date, range: dates(from: picker.min, to: picker.max),
            value: picker.value?.date
        ) { date in
            let day = LocalDate(date)
            guard day != picker.value else { return }
            // Rust assumes that the picker shows this until it says otherwise.
            var shown = picker
            shown.value = day
            node.widget = .datePicker(shown)
            engine.send(node, .pickDate(date: day))
        }
    }
}

private func dates(from first: LocalDate?, to last: LocalDate?) -> ClosedRange<Date> {
    let first = first?.date ?? .distantPast
    return first...max(first, last?.date ?? .distantFuture)
}

/// iOS has no picker for a first and a last day. These are two date pickers, as for the start
/// and the end of an event in Calendar.
private struct DateRangePickerNodeView: View {
    let node: UINode
    let picker: Widget.DateRangePicker
    @Environment(Engine.self) private var engine
    @Environment(\.isInForm) private var isInForm

    var body: some View {
        if isInForm {
            // The section says what they are for, and shows the error.
            if let days = picker.value {
                first(days)
                last(days)
            } else {
                add(picker.names[0])
                add(picker.names[1])
            }
        } else {
            standalone
        }
    }

    private var standalone: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let days = picker.value {
                Text(picker.label).font(.subheadline).foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                VStack(spacing: 8) {
                    first(days)
                    last(days)
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(picker.label)
            } else {
                add(picker.label)
            }
            if let error = picker.error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .multilineTextAlignment(.leading)
    }

    private func first(_ days: Widget.DateRangePicker.Days) -> some View {
        day(
            picker.names[0], days.first.date, in: dates(from: picker.min, to: picker.max)
        ) { first in
            // The last day moves too, if it would be before the first.
            let last = max(first, days.last.date)
            choose(.init(first: LocalDate(first), last: LocalDate(last)))
        }
    }

    private func last(_ days: Widget.DateRangePicker.Days) -> some View {
        day(
            picker.names[1], days.last.date, in: dates(from: days.first, to: picker.max)
        ) { last in
            choose(.init(first: days.first, last: LocalDate(last)))
        }
    }

    private func add(_ label: String) -> some View {
        AddDateView(
            label: label, symbol: "calendar", range: dates(from: picker.min, to: picker.max)
        ) { date in
            choose(.init(first: LocalDate(date), last: LocalDate(date)))
        }
    }

    private func day(
        _ name: String, _ date: Date, in range: ClosedRange<Date>,
        set: @escaping (Date) -> Void
    ) -> some View {
        DatePicker(
            name, selection: Binding(get: { date }, set: set), in: range,
            displayedComponents: .date)
    }

    private func choose(_ days: Widget.DateRangePicker.Days) {
        guard days != picker.value else { return }
        // Rust assumes that the pickers show this until it says otherwise.
        var shown = picker
        shown.value = days
        node.widget = .dateRangePicker(shown)
        engine.send(node, .pickDates(first: days.first, last: days.last))
    }
}

private struct TimePickerNodeView: View {
    let node: UINode
    let picker: Widget.TimePicker
    @Environment(Engine.self) private var engine

    var body: some View {
        PickerNodeView(
            label: picker.label, error: picker.error, symbol: "clock",
            components: .hourAndMinute, range: .distantPast ... .distantFuture,
            value: picker.value?.date
        ) { date in
            let time = LocalTime(date)
            guard time != picker.value else { return }
            // Rust assumes that the picker shows this until it says otherwise.
            var shown = picker
            shown.value = time
            node.widget = .timePicker(shown)
            engine.send(node, .pickTime(time: time))
        }
    }
}

/// The platform's date picker always has a date. Before the user has chosen one there is this
/// button, which starts with today or now, as when Contacts adds a birthday.
private struct AddDateView: View {
    let label: String
    let symbol: String
    let range: ClosedRange<Date>
    let choose: (Date) -> Void

    var body: some View {
        HStack {
            Text(label).frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityHidden(true)
            Button(label, systemImage: symbol) {
                choose(min(max(.now, range.lowerBound), range.upperBound))
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.bordered)
        }
    }
}

private struct PickerNodeView: View {
    let label: String
    let error: String?
    let symbol: String
    let components: DatePickerComponents
    let range: ClosedRange<Date>
    let value: Date?
    let choose: (Date) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let value {
                DatePicker(
                    label, selection: Binding(get: { value }, set: choose), in: range,
                    displayedComponents: components)
            } else {
                AddDateView(label: label, symbol: symbol, range: range, choose: choose)
            }
            if let error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .multilineTextAlignment(.leading)
    }
}

private struct SelectNodeView: View {
    let node: UINode
    let select: Widget.Select
    @Environment(Engine.self) private var engine
    @Environment(\.isInForm) private var isInForm

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if isInForm {
                picker
            } else {
                HStack {
                    Text(select.label).frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityHidden(true)
                    picker.labelsHidden()
                }
            }
            if let error = select.error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .multilineTextAlignment(.leading)
    }

    private var picker: some View {
        Picker(select.label, selection: selected) {
            if select.selected == nil {
                // Something to press before the user has chosen.
                Text(verbatim: "–").tag(Int?.none)
            }
            ForEach(Array(select.options.enumerated()), id: \.offset) { index, option in
                Text(option).tag(Int?.some(index))
            }
        }
        .pickerStyle(.menu)
    }

    private var selected: Binding<Int?> {
        Binding {
            select.selected
        } set: { index in
            guard let index, index != select.selected else { return }
            // Rust assumes that the menu shows this until it says otherwise.
            var shown = select
            shown.selected = index
            node.widget = .select(shown)
            engine.send(node, .select(index: index))
        }
    }
}

private struct MultiSelectNodeView: View {
    let node: UINode
    let select: Widget.MultiSelect
    @Environment(Engine.self) private var engine
    @Environment(\.isInForm) private var isInForm

    private var names: String {
        select.selected.map { select.options[$0] }.joined(separator: ", ")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(select.label).frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityHidden(true)
                Menu {
                    ForEach(Array(select.options.enumerated()), id: \.offset) { index, option in
                        Toggle(option, isOn: isSelected(index))
                    }
                    #if !os(macOS)
                        // Stays open, to choose more than one.
                        .menuActionDismissBehavior(.disabled)
                    #endif
                } label: {
                    HStack(spacing: 4) {
                        Text(names.isEmpty ? "–" : names).lineLimit(1)
                        Image(systemName: "chevron.up.chevron.down").imageScale(.small)
                    }
                    .frame(minHeight: isInForm ? nil : 44)
                    #if !os(macOS)
                        // As in the menu of a `Picker`, so that both end at the same place.
                        .padding(.trailing, isInForm ? 0 : 12)
                    #endif
                    .contentShape(.rect)
                }
                .accessibilityLabel(select.label)
                .accessibilityValue(names)
            }
            if let error = select.error {
                Text(error).font(.footnote).foregroundStyle(.red)
            }
        }
        .multilineTextAlignment(.leading)
    }

    private func isSelected(_ index: Int) -> Binding<Bool> {
        Binding {
            select.selected.contains(index)
        } set: { isOn in
            guard isOn != select.selected.contains(index) else { return }
            // Rust assumes that the menu shows this until it says otherwise.
            var shown = select
            shown.selected.removeAll { $0 == index }
            if isOn { shown.selected = (shown.selected + [index]).sorted() }
            node.widget = .multiSelect(shown)
            engine.send(node, .select(index: index))
        }
    }
}

/// The platform's stepper does not show its number, so it is next to it.
private struct StepperNodeView: View {
    let node: UINode
    let stepper: Widget.Stepper
    @Environment(Engine.self) private var engine

    var body: some View {
        Group {
            if stepper.compact {
                HStack(spacing: 12) {
                    number
                    Stepper(stepper.label, value: value, in: stepper.min...stepper.max)
                        .labelsHidden()
                }
                .fixedSize()
            } else {
                Stepper(value: value, in: stepper.min...stepper.max) {
                    HStack {
                        Text(stepper.label).frame(maxWidth: .infinity, alignment: .leading)
                        number
                    }
                }
            }
        }
        .multilineTextAlignment(.leading)
    }

    private var number: some View {
        Text(stepper.value, format: .number.grouping(.never))
            .monospacedDigit()
            // The stepper says it.
            .accessibilityHidden(true)
    }

    private var value: Binding<Int> {
        Binding {
            stepper.value
        } set: { value in
            guard value != stepper.value else { return }
            // Rust assumes that the control shows this until it says otherwise.
            var changed = stepper
            changed.value = value
            node.widget = .stepper(changed)
            engine.send(node, .step(value: value))
        }
    }
}

/// The engine applies new and removed nodes with an animation, so SwiftUI draws the child that
/// leaves while the new one comes.
private struct AnimatedNodeView: View {
    let node: UINode
    let transition: Widget.Transition
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        // While nothing is shown, it is not there, so a stack has no spacing for it. The views
        // around it move together while it leaves.
        if !node.children.isEmpty {
            // The new child and the old one are in the same place while they change.
            ZStack {
                ForEach(node.children) { NodeView(node: $0).transition(swiftUITransition) }
            }
            .transition(swiftUITransition)
        }
    }

    private var swiftUITransition: AnyTransition {
        // Less movement for those who asked for it.
        if reduceMotion { return .opacity }
        switch transition {
        case .fade: return .opacity
        case .slide:
            return .asymmetric(insertion: .move(edge: .bottom), removal: .move(edge: .top))
                .combined(with: .opacity)
        case .scale: return .scale(scale: 0.8).combined(with: .opacity)
        }
    }
}

/// The sections are in one group, like rows in the Settings app.
private struct AccordionNodeView: View {
    let node: UINode

    var body: some View {
        VStack(spacing: 0) {
            ForEach(node.children) { section in
                if section.id != node.children.first?.id {
                    Divider()
                }
                NodeView(node: section).padding(.trailing)
            }
        }
        .padding(.leading)
        .multilineTextAlignment(.leading)
        .modifier(CardBackground())
    }
}

private struct CardNodeView: View {
    let node: UINode
    let press: String?
    @Environment(Engine.self) private var engine
    @Environment(\.isInGrid) private var isInGrid

    var body: some View {
        if let press {
            Button {
                engine.send(node, .press)
            } label: {
                card
            }
            .buttonStyle(.plain)
            .accessibilityLabel(press)
        } else {
            card
        }
    }

    private var card: some View {
        ChildrenView(node: node)
            .environment(\.isInGrid, false)
            .multilineTextAlignment(.leading)
            .padding()
            // As high as the other cards in the row.
            .frame(
                maxWidth: .infinity, maxHeight: isInGrid ? .infinity : nil, alignment: .topLeading
            )
            .modifier(CardBackground())
            .contentShape(.rect(cornerRadius: 16))
    }
}

private struct CardBackground: ViewModifier {
    @Environment(\.sheet) private var sheet

    func body(content: Content) -> some View {
        content.background(color, in: .rect(cornerRadius: 16))
    }

    private var color: AnyShapeStyle {
        #if os(iOS)
            if sheet == nil {
                return AnyShapeStyle(Color(uiColor: .secondarySystemGroupedBackground))
            }
        #endif
        return AnyShapeStyle(.fill.tertiary)
    }
}

/// How many columns a child of a grid takes.
private struct GridSpan: LayoutValueKey {
    static let defaultValue = 1
}

/// Columns of the same width, and rows as high as their highest child. The children stay
/// the same views when the number of columns changes.
private struct GridLayout: Layout {
    let columns: Int
    let spacing: CGFloat

    private struct Cell {
        let view: LayoutSubview
        let column: Int
        let span: Int
    }

    private func cellWidth(_ width: CGFloat, span: Int = 1) -> CGFloat {
        let column = max(0, (width - spacing * CGFloat(columns - 1)) / CGFloat(columns))
        return column * CGFloat(span) + spacing * CGFloat(span - 1)
    }

    private func rows(_ subviews: Subviews) -> [[Cell]] {
        var rows: [[Cell]] = []
        var column = columns
        for view in subviews {
            let span = min(view[GridSpan.self], columns)
            if column + span > columns {
                rows.append([])
                column = 0
            }
            rows[rows.count - 1].append(Cell(view: view, column: column, span: span))
            column += span
        }
        return rows
    }

    private func height(_ row: [Cell], _ width: CGFloat) -> CGFloat {
        row.map { cell in
            let width = cellWidth(width, span: cell.span)
            return cell.view.sizeThatFits(.init(width: width, height: nil)).height
        }.max() ?? 0
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        var width = proposal.width ?? .infinity
        if !width.isFinite {
            let widest = subviews.map { $0.sizeThatFits(.unspecified).width }.max() ?? 0
            width = widest * CGFloat(columns) + spacing * CGFloat(columns - 1)
        }
        let rows = rows(subviews)
        let heights = rows.map { height($0, width) }.reduce(0, +)
        return CGSize(width: width, height: heights + spacing * CGFloat(max(0, rows.count - 1)))
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        let step = cellWidth(bounds.width) + spacing
        var y = bounds.minY
        for row in rows(subviews) {
            let height = height(row, bounds.width)
            for cell in row {
                let width = cellWidth(bounds.width, span: cell.span)
                cell.view.place(
                    at: CGPoint(x: bounds.minX + CGFloat(cell.column) * step, y: y),
                    proposal: .init(width: width, height: height))
            }
            y += height + spacing
        }
    }
}

#if os(iOS)
    extension Widget.FieldKind {
        fileprivate var keyboard: UIKeyboardType {
            switch self {
            case .text, .name, .address: .default
            case .email: .emailAddress
            case .phone: .phonePad
            case .number: .decimalPad
            }
        }

        /// What the keyboard offers to fill in.
        fileprivate var content: UITextContentType? {
            switch self {
            case .text, .number: nil
            case .name: .name
            case .email: .emailAddress
            case .phone: .telephoneNumber
            case .address: .fullStreetAddress
            }
        }

        fileprivate var capitals: TextInputAutocapitalization? {
            switch self {
            case .name: .words
            case .email: .never
            case .text, .phone, .address, .number: nil
            }
        }
    }
#endif

private struct ListNodeView: View {
    let node: UINode
    let deletable: Bool
    let actions: [Widget.RowAction]
    @Environment(Engine.self) private var engine

    var body: some View {
        List {
            if !actions.isEmpty {
                // With these, SwiftUI doesn't add its own button to delete.
                ForEach(node.children) { row in
                    NodeView(node: row)
                        .swipeActions(allowsFullSwipe: deletable) { buttons(row) }
                }
            } else if deletable {
                ForEach(node.children) { NodeView(node: $0) }
                    .onDelete { delete($0) }
            } else {
                ForEach(node.children) { NodeView(node: $0) }
            }
        }
        .multilineTextAlignment(.leading)
    }

    @ViewBuilder
    private func buttons(_ row: UINode) -> some View {
        // The first one is at the edge, and is what a long swipe does.
        if deletable {
            Button("Delete", systemImage: "trash", role: .destructive) {
                engine.send(node, .delete(row: row.id))
            }
            // Otherwise it has the color of the app.
            .tint(.red)
        }
        ForEach(Array(actions.enumerated()), id: \.offset) { index, action in
            Button(action.label, systemImage: action.icon.symbol) {
                engine.send(node, .rowAction(row: row.id, index: index))
            }
            .tint(engine.theme?.accent.map { Color(rgb: $0.fill) } ?? .blue)
        }
    }

    private func delete(_ offsets: IndexSet) {
        // Look up the rows first, because each event changes the list.
        for row in offsets.map({ node.children[$0].id }) {
            engine.send(node, .delete(row: row))
        }
    }
}

private struct TabsNodeView: View {
    let node: UINode
    let selected: Int
    @Environment(Engine.self) private var engine

    var body: some View {
        TabView(
            selection: Binding(
                get: { selected },
                set: { index in
                    guard index != selected else { return }
                    node.widget = .tabs(selected: index)
                    engine.send(node, .select(index: index))
                })
        ) {
            ForEach(Array(node.children.enumerated()), id: \.element.id) { index, tab in
                if case .tab(let title, let icon, let badge) = tab.widget {
                    Tab(title, systemImage: icon.symbol, value: index) {
                        ChildrenView(node: tab)
                    }
                    // The platform shows nothing for 0.
                    .badge(badge)
                }
            }
        }
        .messageBar(of: engine)
    }
}

extension EnvironmentValues {
    @Entry fileprivate var isInNavigation = false
    /// The sheet that the screen is in.
    @Entry fileprivate var sheet: UINode?
}

private struct NavigationNodeView: View {
    let node: UINode
    @State private var path: [UINode] = []
    @Environment(Engine.self) private var engine

    /// The screens above the root, as the app wants them.
    private var screens: [UINode] { Array(node.children.dropFirst()) }

    var body: some View {
        // The path holds the nodes themselves, so a screen that the app has
        // removed can still be drawn while it slides away.
        NavigationStack(path: $path) {
            if let root = node.children.first {
                NodeView(node: root)
                    .navigationDestination(for: UINode.self) { NodeView(node: $0) }
            }
        }
        .environment(\.isInNavigation, true)
        .onChange(of: screens, initial: true) { path = screens }
        .onChange(of: path) {
            guard path.count < screens.count else { return }
            engine.send(node, .back(depth: path.count))
            path = screens
        }
    }
}

private struct ScreenNodeView: View {
    let node: UINode
    let title: String
    @Environment(\.isInNavigation) private var isInNavigation
    @Environment(\.sheet) private var sheet
    @Environment(Engine.self) private var engine

    private var content: UINode? { node.children.first }
    private var actions: [UINode] {
        node.children.first { $0.widget == .toolbar }?.children ?? []
    }

    var body: some View {
        // SwiftUI shows the title and the toolbar only in a navigation stack.
        if isInNavigation {
            screen
        } else {
            NavigationStack { screen }
        }
    }

    private var screen: some View {
        Group {
            if let content {
                #if os(iOS)
                    // What is around a list or a card has a background that they stand out from.
                    PaneView(node: content)
                        .background(
                            (content.scrollsItself || content.hasCards) && sheet == nil
                                ? Color(uiColor: .systemGroupedBackground) : .clear)
                #else
                    PaneView(node: content)
                #endif
            }
        }
        .overlayPreferenceValue(Suggestions.Key.self) { suggestions in
            if let suggestions { SuggestionsView(suggestions: suggestions) }
        }
        .navigationTitle(title)
        .toolbar {
            if let sheet {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close", systemImage: "xmark") { engine.send(sheet, .close) }
                }
            }
            ToolbarItemGroup(placement: .primaryAction) {
                ForEach(actions) { NodeView(node: $0).environment(\.isInToolbar, true) }
            }
        }
        .modifier(SearchModifier(screen: node))
        .modifier(SheetModifier(screen: node))
        .modifier(AlertModifier(screen: node))
    }
}

/// Shows the search bar of a screen.
private struct SearchModifier: ViewModifier {
    let screen: UINode
    @Environment(Engine.self) private var engine

    private var placement: SearchFieldPlacement {
        #if os(iOS)
            // Otherwise it is only an icon on an iPad, and hidden on an iPhone until the user
            // pulls the screen down.
            .navigationBarDrawer(displayMode: .always)
        #else
            .automatic
        #endif
    }

    @ViewBuilder
    func body(content: Content) -> some View {
        let search = screen.children.first { if case .search = $0.widget { true } else { false } }
        if let search, case .search(let label, let value) = search.widget {
            content.searchable(
                text: text(search, label, value), placement: placement, prompt: Text(label))
        } else {
            content
        }
    }

    private func text(_ search: UINode, _ label: String, _ value: String) -> Binding<String> {
        Binding {
            value
        } set: { text in
            guard text != value else { return }
            // Rust assumes that the bar shows this until it says otherwise.
            search.widget = .search(label: label, value: text)
            engine.send(search, .change(text: text))
        }
    }
}

/// Shows the sheet of a screen.
private struct SheetModifier: ViewModifier {
    let screen: UINode
    /// The node itself, so that a sheet that the app has removed can still be drawn
    /// while it slides away.
    @State private var shown: UINode?
    @Environment(Engine.self) private var engine

    private var sheet: UINode? { screen.children.first { $0.widget == .sheet } }

    func body(content: Content) -> some View {
        content
            .sheet(item: $shown) { sheet in
                ChildrenView(node: sheet)
                    .environment(\.isInNavigation, false)
                    .environment(\.sheet, sheet)
                    .presentationDetents([.medium, .large])
            }
            .onChange(of: sheet, initial: true) { shown = sheet }
            .onChange(of: shown) {
                guard shown == nil, let sheet else { return }
                // The user swiped it away. The app decides, and may keep it.
                engine.send(sheet, .close)
                shown = self.sheet
            }
    }
}

/// Shows the alert of a screen.
private struct AlertModifier: ViewModifier {
    let screen: UINode
    /// Stays while the alert fades away.
    @State private var shown: UINode?
    @State private var isPresented = false
    @Environment(Engine.self) private var engine

    private var alert: UINode? {
        screen.children.first { if case .alert = $0.widget { true } else { false } }
    }

    private var texts: (title: String, message: String, close: String) {
        if case .alert(let title, let message, let close) = shown?.widget {
            (title, message, close)
        } else {
            ("", "", "")
        }
    }

    func body(content: Content) -> some View {
        content
            .alert(texts.title, isPresented: $isPresented, presenting: shown) { alert in
                ForEach(alert.children) { button($0) }
                Button(texts.close, role: .cancel) { engine.send(alert, .close) }
            } message: { _ in
                if !texts.message.isEmpty { Text(texts.message) }
            }
            .onChange(of: alert, initial: true) {
                if let alert { shown = alert }
                isPresented = alert != nil
            }
            .onChange(of: isPresented) {
                guard !isPresented else { return }
                // Every button closes it. The app decides, and may keep it. Look after
                // the button has sent its event.
                Task { if alert != nil { isPresented = true } }
            }
    }

    @ViewBuilder
    private func button(_ node: UINode) -> some View {
        if case .button(let label, _, let style, let disabled) = node.widget {
            let press = { engine.send(node, .press) }
            Group {
                switch style {
                case .standard: Button(label, action: press)
                case .primary: Button(label, action: press).keyboardShortcut(.defaultAction)
                case .destructive: Button(label, role: .destructive, action: press)
                }
            }
            .disabled(disabled)
        }
    }
}

/// A part of the window that scrolls.
private struct PaneView: View {
    let node: UINode

    var body: some View {
        if node.scrollsItself {
            NodeView(node: node)
        } else if node.isForm {
            FormView(node: node)
        } else {
            ScrollView {
                NodeView(node: node)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding()
            }
        }
    }
}

extension UINode {
    fileprivate var hasCards: Bool {
        switch widget {
        case .card, .accordion: true
        case .column, .row, .grid, .cell, .animated: children.contains(where: \.hasCards)
        default: false
        }
    }

    fileprivate var span: Int {
        if case .cell(let columns) = widget { columns } else { 1 }
    }

    /// A list has no size of its own inside a scroll view.
    fileprivate var scrollsItself: Bool {
        switch widget {
        case .list, .tabs, .navigation: true
        case .column, .row, .animated: children.contains(where: \.scrollsItself)
        default: false
        }
    }
}

extension Widget.Gap {
    func points(standard: CGFloat) -> CGFloat {
        switch self {
        case .none: 0
        case .small: 4
        case .standard: standard
        case .large: 24
        }
    }
}

extension Widget.Align {
    fileprivate var horizontal: HorizontalAlignment {
        switch self {
        case .start: .leading
        case .center: .center
        case .end: .trailing
        }
    }

    fileprivate var vertical: VerticalAlignment {
        switch self {
        case .start: .top
        case .center: .center
        case .end: .bottom
        }
    }

    fileprivate var text: TextAlignment {
        switch self {
        case .start: .leading
        case .center: .center
        case .end: .trailing
        }
    }
}

extension Widget.IconName {
    var symbol: String {
        switch self {
        case .add: "plus"
        case .cart: "cart"
        case .collapse: "chevron.up"
        case .delete: "trash"
        case .edit: "pencil"
        case .expand: "chevron.down"
        case .filter: "line.3.horizontal.decrease"
        case .list: "list.bullet"
        case .note: "note.text"
        case .search: "magnifyingglass"
        case .settings: "gearshape"
        case .star: "star"
        }
    }
}
