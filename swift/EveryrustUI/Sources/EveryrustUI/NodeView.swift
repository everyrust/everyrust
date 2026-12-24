import SwiftUI

/// Draws the UI of an ``Engine``.
public struct EngineView: View {
    private let engine: Engine
    @Environment(\.colorScheme) private var colorScheme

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
}

struct NodeView: View {
    let node: UINode
    @Environment(Engine.self) private var engine
    @Environment(\.multilineTextAlignment) private var textAlignment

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
            styledText(value, style)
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
        case .list(let deletable):
            ListNodeView(node: node, deletable: deletable)
        case .tabs(let selected):
            TabsNodeView(node: node, selected: selected)
        case .navigation:
            NavigationNodeView(node: node)
        case .screen(let title):
            ScreenNodeView(node: node, title: title)
        case .image(let source, let label, let size):
            ImageNodeView(source: source, label: label, size: size)
        case .toggle(let label, let on):
            Toggle(
                label,
                isOn: Binding {
                    on
                } set: { value in
                    guard value != on else { return }
                    // Rust assumes that the switch shows this until it says otherwise.
                    node.widget = .toggle(label: label, on: value)
                    engine.send(node, .toggle(on: value))
                })
        case .tab, .toolbar, .sheet, .alert:
            // Their parents draw these.
            ChildrenView(node: node)
        }
    }

    @ViewBuilder
    private func styledText(_ value: String, _ style: Widget.TextStyle) -> some View {
        switch style {
        case .title: Text(value).font(.title.bold()).accessibilityAddTraits(.isHeader)
        case .headline: Text(value).font(.headline)
        case .body: Text(value)
        case .caption: Text(value).font(.caption).foregroundStyle(.secondary)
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
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        // Here and not around the whole app, because a sheet doesn't inherit it.
        styled.buttonBorderShape(engine.theme?.buttons.shape ?? .automatic)
    }

    /// A finger needs this much room, also if the label is short.
    private var minSize: CGFloat? {
        style == .primary || isInToolbar ? nil : 44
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
        case .destructive:
            button(role: .destructive).buttonStyle(.borderless)
        case .standard where isInRow:
            // Otherwise a tap anywhere on a list row presses every button in it.
            button().buttonStyle(.borderless)
        case .standard:
            button()
        }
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
                    if style == .primary, isEnabled, let accent = engine.theme?.accent {
                        labelView.foregroundStyle(Color(rgb: accent.onFill))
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

    var body: some View {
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
    }

    private var input: some View {
        TextField(
            field.label, text: text, prompt: Text(verbatim: ""),
            axis: field.multiline ? .vertical : .horizontal
        )
        .autocorrectionDisabled(field.kind == .name || field.kind == .email)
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
            guard text != field.value else { return }
            // Rust assumes that the field shows this until it says otherwise.
            var shown = field
            shown.value = text
            node.widget = .textField(shown)
            engine.send(node, .change(text: text))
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
    @Environment(Engine.self) private var engine

    var body: some View {
        List {
            if deletable {
                ForEach(node.children) { NodeView(node: $0) }
                    .onDelete { delete($0) }
            } else {
                ForEach(node.children) { NodeView(node: $0) }
            }
        }
        .multilineTextAlignment(.leading)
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
                if case .tab(let title, let icon) = tab.widget {
                    Tab(title, systemImage: icon.symbol, value: index) {
                        ChildrenView(node: tab)
                    }
                }
            }
        }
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
                    // What is around a list has the same background as the list.
                    PaneView(node: content)
                        .background(
                            content.scrollsItself && sheet == nil
                                ? Color(uiColor: .systemGroupedBackground) : .clear)
                #else
                    PaneView(node: content)
                #endif
            }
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
        .modifier(SheetModifier(screen: node))
        .modifier(AlertModifier(screen: node))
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
    /// A list has no size of its own inside a scroll view.
    fileprivate var scrollsItself: Bool {
        switch widget {
        case .list, .tabs, .navigation: true
        case .column, .row: children.contains(where: \.scrollsItself)
        default: false
        }
    }
}

extension Widget.Gap {
    fileprivate func points(standard: CGFloat) -> CGFloat {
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
        case .delete: "trash"
        case .edit: "pencil"
        case .list: "list.bullet"
        case .note: "note.text"
        case .search: "magnifyingglass"
        case .settings: "gearshape"
        }
    }
}
