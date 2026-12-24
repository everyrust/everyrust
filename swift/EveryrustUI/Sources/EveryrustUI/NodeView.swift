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
                .buttonBorderShape(engine.theme?.buttons.shape ?? .automatic)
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
}

struct NodeView: View {
    let node: UINode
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
        case .button(let label, let icon, let style):
            ButtonNodeView(node: node, label: label, icon: icon, style: style)
        case .textField(let label, let value, let multiline):
            TextFieldNodeView(node: node, label: label, value: value, multiline: multiline)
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
        case .tab, .toolbar:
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

    var body: some View {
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
                    .foregroundStyle(Color.primary)
            } else {
                Group {
                    if style == .primary, let accent = engine.theme?.accent {
                        labelView.foregroundStyle(Color(rgb: accent.onFill))
                    } else {
                        // The button's style decides.
                        labelView
                    }
                }
                .frame(maxWidth: node.fill ? .infinity : nil)
            }
        }
        .accessibilityLabel(label)
    }
}

private struct TextFieldNodeView: View {
    let node: UINode
    let label: String
    let value: String
    let multiline: Bool
    @Environment(Engine.self) private var engine

    var body: some View {
        TextField(label, text: text, axis: multiline ? .vertical : .horizontal)
            .textFieldStyle(.roundedBorder)
            .multilineTextAlignment(.leading)
    }

    private var text: Binding<String> {
        Binding {
            value
        } set: { text in
            guard text != value else { return }
            // Rust assumes that the field shows this until it says otherwise.
            node.widget = .textField(label: label, value: text, multiline: multiline)
            engine.send(node, .change(text: text))
        }
    }
}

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
                PaneView(node: content)
            }
        }
        .navigationTitle(title)
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                ForEach(actions) { NodeView(node: $0) }
            }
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
