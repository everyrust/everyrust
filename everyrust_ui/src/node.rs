use std::fmt;

use serde::Serialize;

/// What a node is, and everything a renderer needs to know to draw it.
///
/// Children and event handlers are not part of the widget. They live on the
/// [`Node`].
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Widget {
    Text {
        value: String,
        style: TextStyle,
    },
    /// If the node has children they are the button's content, and `label` is
    /// what assistive technology reads.
    Button {
        label: String,
        icon: Option<IconName>,
        style: ButtonStyle,
    },
    TextField {
        label: String,
        value: String,
        multiline: bool,
    },
    Icon {
        name: IconName,
        label: String,
    },
    Row {
        gap: Gap,
        align: Align,
    },
    Column {
        gap: Gap,
        align: Align,
    },
    List {
        deletable: bool,
    },
    /// Children are [`Widget::Tab`]s.
    Tabs {
        selected: usize,
    },
    Tab {
        title: String,
        icon: IconName,
    },
    /// Children are [`Widget::Screen`]s, from the root to the visible one.
    Navigation,
    Screen {
        title: String,
    },
    /// The actions of the [`Widget::Screen`] that contains it.
    Toolbar,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextStyle {
    Title,
    Headline,
    #[default]
    Body,
    Caption,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ButtonStyle {
    #[default]
    Standard,
    /// The main action of a screen.
    Primary,
    /// An action that destroys something.
    Destructive,
}

/// The space between the children of a [`Row`] or [`Column`].
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Gap {
    None,
    /// For things that belong together, such as a name and its price.
    Small,
    /// What the platform uses between controls.
    #[default]
    Standard,
    /// Between groups.
    Large,
}

/// Where the children of a [`Row`] or [`Column`] are. The start is the left side, or the
/// right side in languages such as Arabic.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Start,
    Center,
    End,
}

/// An icon by meaning. Each renderer picks the platform's own symbol.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum IconName {
    Add,
    Delete,
    Edit,
    List,
    Note,
    Search,
    Settings,
}

type With<T, Event> = Box<dyn Fn(T) -> Event + Send + Sync>;

/// Turns what the user did into one of the app's events.
pub(crate) enum Handler<Event> {
    Press(Box<dyn Fn() -> Event + Send + Sync>),
    Change(With<String, Event>),
    Select(With<usize, Event>),
    Back(With<usize, Event>),
    Delete(With<String, Event>),
}

/// One element of the UI tree.
pub struct Node<Event> {
    pub(crate) key: Option<String>,
    pub(crate) widget: Widget,
    pub(crate) fill: bool,
    pub(crate) handler: Option<Handler<Event>>,
    pub(crate) children: Vec<Self>,
}

impl<Event> Node<Event> {
    const fn new(widget: Widget) -> Self {
        Self {
            key: None,
            widget,
            fill: false,
            handler: None,
            children: Vec::new(),
        }
    }

    /// The widget this node draws. Useful in tests of an app's `view`.
    #[must_use]
    pub const fn widget(&self) -> &Widget {
        &self.widget
    }

    /// Whether the node takes all the free width. See [`View::fill`].
    #[must_use]
    pub const fn fills(&self) -> bool {
        self.fill
    }

    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

impl<Event> fmt::Debug for Node<Event> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("key", &self.key)
            .field("widget", &self.widget)
            .field("fill", &self.fill)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

/// Anything that can be placed in the UI tree.
pub trait View<Event>: Into<Node<Event>> {
    /// Give this node an identity among its siblings.
    ///
    /// Use a key that is unique within the parent for items that can be added,
    /// removed or reordered. The native control, with its focus and scroll
    /// position, then follows the item and not its position.
    fn key(self, key: impl Into<String>) -> Node<Event> {
        let mut node = self.into();
        node.key = Some(key.into());
        node
    }

    /// Take all the free width.
    ///
    /// In a [`Row`] this pushes what comes next to the other side, and children that
    /// fill share the width equally. A row or column with a child that fills also
    /// fills. A [`TextField`], a [`List`] and a button with content always do.
    fn fill(self) -> Node<Event> {
        let mut node = self.into();
        node.fill = true;
        node
    }
}

impl<Event, T: Into<Node<Event>>> View<Event> for T {}

#[derive(Debug, Clone)]
pub struct Text {
    value: String,
    style: TextStyle,
}

impl Text {
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            style: TextStyle::Body,
        }
    }

    #[must_use]
    pub const fn title(mut self) -> Self {
        self.style = TextStyle::Title;
        self
    }

    #[must_use]
    pub const fn headline(mut self) -> Self {
        self.style = TextStyle::Headline;
        self
    }

    #[must_use]
    pub const fn caption(mut self) -> Self {
        self.style = TextStyle::Caption;
        self
    }
}

impl<Event> From<Text> for Node<Event> {
    fn from(text: Text) -> Self {
        Self::new(Widget::Text {
            value: text.value,
            style: text.style,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Icon {
    name: IconName,
    label: String,
}

impl Icon {
    /// `label` is what assistive technology reads. Leave it empty if the icon is
    /// only decoration.
    pub fn new(name: IconName, label: impl Into<String>) -> Self {
        Self {
            name,
            label: label.into(),
        }
    }
}

impl<Event> From<Icon> for Node<Event> {
    fn from(icon: Icon) -> Self {
        Self::new(Widget::Icon {
            name: icon.name,
            label: icon.label,
        })
    }
}

pub struct Button<Event> {
    label: String,
    icon: Option<IconName>,
    style: ButtonStyle,
    content: Option<Node<Event>>,
    event: Event,
}

impl<Event> Button<Event> {
    /// A button that sends `event` each time it is pressed.
    pub fn new(label: impl Into<String>, event: Event) -> Self {
        Self {
            label: label.into(),
            icon: None,
            style: ButtonStyle::Standard,
            content: None,
            event,
        }
    }

    #[must_use]
    pub const fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub const fn primary(mut self) -> Self {
        self.style = ButtonStyle::Primary;
        self
    }

    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.style = ButtonStyle::Destructive;
        self
    }

    /// Draw `content` in place of the label, for example in a list row.
    #[must_use]
    pub fn content(mut self, content: impl View<Event>) -> Self {
        self.content = Some(content.into());
        self
    }
}

impl<Event: Clone + Send + Sync + 'static> From<Button<Event>> for Node<Event> {
    fn from(button: Button<Event>) -> Self {
        let event = button.event;
        let mut node = Self::new(Widget::Button {
            label: button.label,
            icon: button.icon,
            style: button.style,
        });
        node.handler = Some(Handler::Press(Box::new(move || event.clone())));
        node.fill = button.content.is_some();
        node.children.extend(button.content);
        node
    }
}

pub struct TextField<Event> {
    label: String,
    value: String,
    multiline: bool,
    on_change: With<String, Event>,
}

impl<Event> TextField<Event> {
    /// A field that always shows `value`. `on_change` receives the whole new
    /// text on every edit.
    pub fn new(
        label: impl Into<String>,
        value: impl Into<String>,
        on_change: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            multiline: false,
            on_change: Box::new(on_change),
        }
    }

    #[must_use]
    pub const fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }
}

impl<Event> From<TextField<Event>> for Node<Event> {
    fn from(field: TextField<Event>) -> Self {
        let mut node = Self::new(Widget::TextField {
            label: field.label,
            value: field.value,
            multiline: field.multiline,
        });
        node.handler = Some(Handler::Change(field.on_change));
        node.fill = true;
        node
    }
}

macro_rules! container {
    ($(#[$doc:meta])* $name:ident, $align:ident, $(#[$align_doc:meta])*) => {
        $(#[$doc])*
        pub struct $name<Event> {
            gap: Gap,
            align: Align,
            children: Vec<Node<Event>>,
        }

        impl<Event> $name<Event> {
            #[must_use]
            pub const fn new() -> Self {
                Self {
                    gap: Gap::Standard,
                    align: Align::$align,
                    children: Vec::new(),
                }
            }

            /// The space between the children.
            #[must_use]
            pub const fn gap(mut self, gap: Gap) -> Self {
                self.gap = gap;
                self
            }

            $(#[$align_doc])*
            #[must_use]
            pub const fn align(mut self, align: Align) -> Self {
                self.align = align;
                self
            }

            #[must_use]
            pub fn child(mut self, child: impl View<Event>) -> Self {
                self.children.push(child.into());
                self
            }

            #[must_use]
            pub fn children<V: View<Event>>(
                mut self,
                children: impl IntoIterator<Item = V>,
            ) -> Self {
                self.children.extend(children.into_iter().map(Into::into));
                self
            }
        }

        impl<Event> Default for $name<Event> {
            fn default() -> Self {
                Self::new()
            }
        }

        impl<Event> From<$name<Event>> for Node<Event> {
            fn from(container: $name<Event>) -> Self {
                let mut node = Self::new(Widget::$name {
                    gap: container.gap,
                    align: container.align,
                });
                // A column needs a width that its children can be in the center of.
                node.fill = container.children.iter().any(|child| child.fill)
                    || matches!(node.widget, Widget::Column { align, .. } if align != Align::Start);
                node.children = container.children;
                node
            }
        }
    };
}

container!(
    /// Children side by side.
    ///
    /// ```
    /// # use everyrust_ui::prelude::*;
    /// # let row: Node<()> =
    /// Row::new()
    ///     .child(Text::new("Apples: 3").fill())
    ///     .child(Button::new("Add", ()))
    /// # .into();
    /// ```
    ///
    /// Text that can be long should [fill](View::fill). Otherwise it can take the space
    /// of what comes next.
    Row,
    Center,
    /// Where the children are from top to bottom, if one is higher than another. The
    /// default is the center.
);
container!(
    /// Children from top to bottom.
    Column,
    Start,
    /// Where the children are from side to side. The default is the start. In the center
    /// or at the end, the column [fills](View::fill).
);

/// A scrolling list. Only the visible rows are drawn, so it can be long.
pub struct List<Event> {
    rows: Vec<Node<Event>>,
    on_delete: Option<With<String, Event>>,
}

impl<Event> List<Event> {
    /// A list with one row for each item. `key` identifies an item, and has to
    /// be unique within the list.
    pub fn new<T, K: Into<String>, V: View<Event>>(
        items: impl IntoIterator<Item = T>,
        key: impl Fn(&T) -> K,
        row: impl Fn(T) -> V,
    ) -> Self {
        Self {
            rows: items
                .into_iter()
                .map(|item| {
                    let key = key(&item);
                    row(item).key(key)
                })
                .collect(),
            on_delete: None,
        }
    }

    /// Let the user delete rows with the platform's own gesture. The handler
    /// receives the key of the row.
    #[must_use]
    pub fn on_delete(mut self, event: impl Fn(String) -> Event + Send + Sync + 'static) -> Self {
        self.on_delete = Some(Box::new(event));
        self
    }
}

impl<Event> From<List<Event>> for Node<Event> {
    fn from(list: List<Event>) -> Self {
        let mut node = Self::new(Widget::List {
            deletable: list.on_delete.is_some(),
        });
        node.handler = list.on_delete.map(Handler::Delete);
        node.fill = true;
        node.children = list.rows;
        node
    }
}

/// The app's top-level sections.
pub struct Tabs<Event> {
    selected: usize,
    tabs: Vec<Node<Event>>,
    on_select: With<usize, Event>,
}

impl<Event> Tabs<Event> {
    pub fn new(
        selected: usize,
        on_select: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            selected,
            tabs: Vec::new(),
            on_select: Box::new(on_select),
        }
    }

    #[must_use]
    pub fn tab(
        mut self,
        title: impl Into<String>,
        icon: IconName,
        content: impl View<Event>,
    ) -> Self {
        let mut tab = Node::new(Widget::Tab {
            title: title.into(),
            icon,
        });
        tab.children.push(content.into());
        self.tabs.push(tab);
        self
    }
}

impl<Event> From<Tabs<Event>> for Node<Event> {
    fn from(tabs: Tabs<Event>) -> Self {
        let mut node = Self::new(Widget::Tabs {
            selected: tabs.selected,
        });
        node.handler = Some(Handler::Select(tabs.on_select));
        node.children = tabs.tabs;
        node
    }
}

/// One screen, with a title and toolbar actions.
pub struct Screen<Event> {
    title: String,
    toolbar: Vec<Node<Event>>,
    content: Node<Event>,
}

impl<Event> Screen<Event> {
    pub fn new(title: impl Into<String>, content: impl View<Event>) -> Self {
        Self {
            title: title.into(),
            toolbar: Vec::new(),
            content: content.into(),
        }
    }

    #[must_use]
    pub fn toolbar(mut self, button: Button<Event>) -> Self
    where
        Event: Clone + Send + Sync + 'static,
    {
        self.toolbar.push(button.into());
        self
    }
}

impl<Event> From<Screen<Event>> for Node<Event> {
    fn from(screen: Screen<Event>) -> Self {
        let mut node = Self::new(Widget::Screen {
            title: screen.title,
        });
        node.children.push(screen.content);
        if !screen.toolbar.is_empty() {
            let mut toolbar = Self::new(Widget::Toolbar);
            toolbar.children = screen.toolbar;
            node.children.push(toolbar);
        }
        node
    }
}

/// A stack of screens. The app's model decides which screens are on it.
pub struct Navigation<Event> {
    screens: Vec<Node<Event>>,
    on_back: With<usize, Event>,
}

impl<Event> Navigation<Event> {
    /// `on_back` receives how many screens above the root are left after the
    /// user went back. The app then has to remove the others in its next view.
    pub fn new(
        root: Screen<Event>,
        on_back: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            screens: vec![root.into()],
            on_back: Box::new(on_back),
        }
    }

    /// Put a screen on top. `key` identifies what it shows, so that going from
    /// one item to another opens a new screen.
    #[must_use]
    pub fn push(mut self, key: impl Into<String>, screen: Screen<Event>) -> Self {
        self.screens.push(screen.key(key));
        self
    }
}

impl<Event> From<Navigation<Event>> for Node<Event> {
    fn from(navigation: Navigation<Event>) -> Self {
        let mut node = Self::new(Widget::Navigation);
        node.handler = Some(Handler::Back(navigation.on_back));
        node.children = navigation.screens;
        node
    }
}
