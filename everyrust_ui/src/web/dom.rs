//! Turns nodes into HTML elements.

use std::collections::{BTreeSet, HashMap};

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Document, Element, FocusOptions, HtmlDialogElement, HtmlElement, HtmlInputElement,
    HtmlSelectElement, HtmlTextAreaElement,
};

use super::{dates, popup, window};
use crate::{
    Action, Align, ButtonStyle, Corners, Date, Days, FieldKind, Gap, IconName, ImageSize, NodeId,
    Patch, RowAction, TextStyle, Theme, Transition, Widget, WireNode,
};

const ID: &str = "data-id";
const PLUGIN: &str = "data-plugin";

/// A node on screen.
struct View {
    widget: Widget,
    /// The element that the parent contains. It is a wrapper for the row of a list.
    outer: Element,
    element: Element,
}

/// The buttons that each row of a list has.
#[derive(Clone)]
struct RowButtons {
    deletable: bool,
    actions: Vec<RowAction>,
}

impl RowButtons {
    /// `None` if the widget is not a list.
    fn of(widget: &Widget) -> Option<Self> {
        match widget {
            Widget::List { deletable, actions } => Some(Self {
                deletable: *deletable,
                actions: actions.clone(),
            }),
            _ => None,
        }
    }
}

/// What to bring back when the user returns to a screen.
#[derive(Default)]
struct Place {
    focus: Option<Element>,
    scroll: i32,
}

pub struct Dom {
    document: Document,
    /// Our style sheet, and the theme.
    style: Element,
    views: HashMap<NodeId, View>,
    tabs: BTreeSet<NodeId>,
    navigations: BTreeSet<NodeId>,
    dialogs: BTreeSet<NodeId>,
    places: HashMap<NodeId, Place>,
}

/// The node that `element` draws.
pub fn id(element: &Element) -> Option<NodeId> {
    element.get_attribute(ID)?.parse().ok()
}

/// Whether a plugin drew the node that `element` is a part of.
pub fn is_of_plugin(element: &Element) -> bool {
    let node = element.closest("[data-id]").ok().flatten();
    node.is_some_and(|node| node.has_attribute(PLUGIN))
}

/// The node that `element` is a part of.
pub fn owner(element: &Element) -> Option<NodeId> {
    id(&element.closest("[data-id]").ok()??)
}

pub fn focus(element: Option<&Element>) {
    if let Some(element) = element.and_then(|e| e.dyn_ref::<HtmlElement>()) {
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = element.focus_with_options(&options);
    }
}

pub fn show_failure() {
    if let Some(body) = window().document().and_then(|d| d.body()) {
        body.set_inner_html("<p class=\"er-failure\" role=\"alert\">The app stopped. Reload the page to start it again.</p>");
    }
}

/// Let a screen reader say this.
pub fn say(text: &str) {
    let document = window().document().expect("a window has a document");
    let status = document.query_selector(".er-status");
    let line = document.create_element("p").expect("the tag is valid");
    line.set_text_content(Some(text));
    if let Some(status) = status.expect("the selector is valid") {
        // A new element, so that the same text is said again.
        status.replace_children_with_node_1(&line);
    }
}

fn set(element: &Element, name: &str, value: &str) {
    element
        .set_attribute(name, value)
        .expect("the attribute name is valid");
}

fn set_hidden(element: &Element, hidden: bool) {
    element
        .toggle_attribute_with_force("hidden", hidden)
        .expect("the attribute name is valid");
}

fn set_fill(element: &Element, fill: bool) {
    element
        .toggle_attribute_with_force("data-fill", fill)
        .expect("the attribute name is valid");
}

fn append(parent: &Element, child: &Element) {
    parent.append_child(child).expect("elements can be nested");
}

fn children(element: &Element) -> impl Iterator<Item = Element> {
    let children = element.children();
    (0..children.length()).filter_map(move |i| children.item(i))
}

fn part(element: &Element, class: &str) -> Element {
    children(element)
        .find(|child| child.class_name() == class)
        .expect("the element was made with this part")
}

const STYLE: &str = include_str!("style.css");

impl Dom {
    pub fn new() -> Self {
        let document = window().document().expect("a window has a document");
        let style = document.create_element("style").expect("the tag is valid");
        let dom = Self {
            document,
            style,
            views: HashMap::new(),
            tabs: BTreeSet::new(),
            navigations: BTreeSet::new(),
            dialogs: BTreeSet::new(),
            places: HashMap::new(),
        };
        dom.style.set_text_content(Some(STYLE));
        // First, so that the page's own styles win.
        let head = dom.document.head().expect("the document has a head");
        head.prepend_with_node_1(&dom.style)
            .expect("the head accepts a style");
        dom
    }

    pub fn set_theme(&self, theme: &Theme) {
        let mut css = String::new();
        if let Some(accent) = &theme.accent {
            css += &format!(
                "--er-accent: light-dark({}, {}); --er-primary: {}; --er-on-primary: {};",
                accent.light.css(),
                accent.dark.css(),
                accent.fill.css(),
                accent.on_fill.css(),
            );
        }
        css += match theme.buttons {
            Corners::Platform => "",
            Corners::Square => "--er-button-corners: 0;",
            Corners::Rounded => "--er-button-corners: 0.5rem;",
            Corners::Round => "--er-button-corners: 10rem;",
        };
        self.style
            .set_text_content(Some(&format!("{STYLE}\n:root {{ {css} }}")));
    }

    fn create(&self, tag: &str, class: &str) -> Element {
        let element = self.document.create_element(tag).expect("the tag is valid");
        if !class.is_empty() {
            element.set_class_name(class);
        }
        element
    }

    fn view(&self, id: NodeId) -> &View {
        // Patches come from the same process, so this would be a bug in Rust.
        self.views.get(&id).expect("the node is on screen")
    }

    pub fn apply(&mut self, patches: Vec<Patch>) {
        let before = self.visible_screen();
        if let Some(screen) = before {
            let element = &self.view(screen).element;
            let focus = self
                .document
                .active_element()
                .filter(|active| element.contains(Some(active)));
            let scroll = element.scroll_top();
            self.places.insert(screen, Place { focus, scroll });
        }
        for patch in patches {
            self.patch(patch);
        }
        self.show_tabs();
        self.show_navigations();
        self.show_dialogs();
        self.arrive(before);
    }

    fn patch(&mut self, patch: Patch) {
        match patch {
            Patch::Root { node } => {
                self.views.clear();
                self.tabs.clear();
                self.navigations.clear();
                self.places.clear();
                let root = self.mount(node, None);
                let body = self.document.body().expect("the document has a body");
                // It has to be there before the first message.
                let status = self
                    .document
                    .create_element("div")
                    .expect("the tag is valid");
                status.set_class_name("er-status");
                set(&status, "role", "status");
                body.replace_children_with_node_2(&root, &status);
            }
            Patch::Update { id, widget, fill } => {
                let view = self.view(id);
                set_fill(&view.element, fill);
                self.paint(&view.element, &widget, Some(&view.widget));
                self.views.get_mut(&id).expect("found above").widget = widget;
            }
            Patch::Insert {
                parent,
                before,
                node,
            } => {
                let id = node.id;
                let parent_widget = &self.view(parent).widget;
                let buttons = RowButtons::of(parent_widget);
                let is_animated = matches!(parent_widget, Widget::Animated { .. });
                let element = self.mount(node, buttons.as_ref());
                if is_animated {
                    // The style sheet lets it come in from its first style.
                    set(&element, "data-enter", "");
                }
                self.place(parent, id, before);
            }
            Patch::Move { parent, id, before } => self.place(parent, id, before),
            Patch::Remove { parent, id } => {
                if matches!(self.view(parent).widget, Widget::Animated { .. }) {
                    self.leave(id);
                } else {
                    self.remove(id);
                }
            }
        }
    }

    /// Where the parent keeps a child like this.
    fn container(&self, parent: NodeId, child: &Widget) -> Element {
        let view = self.view(parent);
        match (&view.widget, child) {
            (Widget::Screen { .. }, Widget::Toolbar | Widget::Search { .. }) => {
                part(&view.element, "er-header")
            }
            (Widget::Screen { .. }, Widget::Sheet | Widget::Alert { .. }) => view.element.clone(),
            (Widget::Screen { .. }, _) => part(&view.element, "er-body"),
            (Widget::Alert { .. }, _) => part(&view.element, "er-actions"),
            (Widget::Tabs { .. }, _) => part(&view.element, "er-panels"),
            (Widget::Section { .. }, _) => part(&view.element, "er-section-body"),
            _ => view.element.clone(),
        }
    }

    fn place(&self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        let child = self.view(child);
        let container = self.container(parent, &child.widget);
        let before = before
            .map(|id| &self.view(id).outer)
            // The parts of the header are not next to the content.
            .filter(|e| e.parent_element().as_ref() == Some(&container));
        container
            .insert_before(&child.outer, before.map(AsRef::as_ref))
            .expect("`before` is in the container");
    }

    /// Make the elements for a node. The row of a list has `buttons`.
    fn mount(&mut self, node: WireNode, buttons: Option<&RowButtons>) -> Element {
        let WireNode {
            id,
            widget,
            fill,
            children,
        } = node;
        let element = self.make(&widget);
        set(&element, ID, &id.to_string());
        set_fill(&element, fill);
        self.paint(&element, &widget, None);

        let outer = if let Some(buttons) = buttons {
            let row = self.create("li", "er-row");
            append(&row, &element);
            self.add_row_buttons(&row, buttons);
            row
        } else {
            element.clone()
        };
        match widget {
            Widget::Tabs { .. } => {
                self.tabs.insert(id);
            }
            Widget::Navigation => {
                self.navigations.insert(id);
            }
            Widget::Sheet | Widget::Alert { .. } => {
                self.dialogs.insert(id);
            }
            _ => {}
        }
        let rows = RowButtons::of(&widget);
        self.views.insert(
            id,
            View {
                widget,
                outer: outer.clone(),
                element: element.clone(),
            },
        );
        for child in children {
            let container = self.container(id, &child.widget);
            let child = self.mount(child, rows.as_ref());
            append(&container, &child);
        }
        outer
    }

    fn remove(&mut self, id: NodeId) {
        let element = &self.view(id).element;
        if let Some(dialog) = element.dyn_ref::<HtmlDialogElement>() {
            // Gives the focus back to where it was.
            dialog.close();
        }
        self.view(id).outer.remove();
        self.forget(id);
    }

    /// Lets the style sheet move the content of an animation away, and then removes it. It
    /// is no longer a node.
    fn leave(&mut self, id: NodeId) {
        let outer = self.view(id).outer.clone();
        self.forget(id);
        if reduces_motion() {
            outer.remove();
            return;
        }
        set(&outer, "data-leave", "");
        // A screen reader and the keyboard no longer find it.
        set(&outer, "inert", "");
        let _ = outer.remove_attribute(ID);
        let remove = Closure::once_into_js(move || outer.remove());
        // A little longer than the transitions in the style sheet.
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(remove.unchecked_ref(), 300)
            .expect("a window has timers");
    }

    fn forget(&mut self, id: NodeId) {
        let Some(view) = self.views.remove(&id) else {
            return;
        };
        self.tabs.remove(&id);
        self.dialogs.remove(&id);
        self.navigations.remove(&id);
        self.places.remove(&id);
        if view.element.child_element_count() > 0 {
            let inside = view
                .element
                .query_selector_all("[data-id]")
                .expect("the selector is valid");
            for i in 0..inside.length() {
                let element = inside.item(i).and_then(|node| node.dyn_into().ok());
                if let Some(id) = element.as_ref().and_then(self::id) {
                    self.forget(id);
                }
            }
        }
    }

    /// The element for a widget, with its fixed parts.
    fn make(&self, widget: &Widget) -> Element {
        match widget {
            Widget::Plugin { name, web, .. } => {
                let element = (web.create)(&self.document).unwrap_or_else(|error| {
                    web_sys::console::error_2(&format!("{name} can't be drawn").into(), &error);
                    self.create("div", "")
                });
                set(&element, PLUGIN, name);
                element
            }
            Widget::Text { .. } => self.create("div", ""),
            Widget::DateText { .. } | Widget::TimeText { .. } => self.create("time", ""),
            Widget::Button { .. } => {
                let button = self.create("button", "");
                set(&button, "type", "button");
                append(&button, &self.create("span", "er-label"));
                button
            }
            Widget::TextField { multiline, .. } => {
                let field = self.labelled(&self.field(*multiline));
                let list = self.create("ul", "er-suggestions");
                set(&list, "role", "listbox");
                append(&field, &list);
                field
            }
            Widget::MultiSelect { .. } => {
                // The browser has no menu for several choices.
                let menu = self.create("details", "er-menu");
                append(&menu, &self.create("summary", "er-input"));
                let options = self.create("div", "er-options");
                set(&options, "role", "group");
                append(&menu, &options);
                self.labelled(&menu)
            }
            Widget::DatePicker { .. } | Widget::TimePicker { .. } => {
                let input = self.create("input", "er-input");
                let is_date = matches!(widget, Widget::DatePicker { .. });
                set(&input, "type", if is_date { "date" } else { "time" });
                self.labelled(&input)
            }
            Widget::DateRangePicker { .. } => self.date_range(),
            Widget::Select { .. } => self.labelled(&self.create("select", "er-input")),
            Widget::Icon { .. } => self.create("span", "er-icon"),
            Widget::Row { .. } => self.create("div", "er-line"),
            Widget::Column { .. } => self.create("div", "er-column"),
            Widget::List { .. } => {
                let list = self.create("ul", "er-list");
                // Safari drops the meaning of a list without bullets.
                set(&list, "role", "list");
                list
            }
            Widget::Tabs { .. } => {
                let tabs = self.create("div", "er-tabs");
                append(&tabs, &self.create("nav", "er-bar"));
                append(&tabs, &self.create("div", "er-panels"));
                tabs
            }
            Widget::Tab { .. } => self.create("div", "er-panel"),
            Widget::Navigation => self.create("div", "er-navigation"),
            Widget::Screen { .. } => {
                let screen = self.create("section", "er-screen");
                let header = self.create("header", "er-header");
                let back = self.icon_button("er-back", "Back", BACK);
                // A navigation shows it if there is a screen to go back to.
                set_hidden(&back, true);
                append(&header, &back);
                let title = self.create("h1", "er-title");
                // Lets us move the focus here when the screen opens.
                set(&title, "tabindex", "-1");
                append(&header, &title);
                append(&screen, &header);
                append(&screen, &self.create("div", "er-body"));
                screen
            }
            Widget::Toolbar => self.create("div", "er-toolbar"),
            Widget::Search { .. } => {
                let search = self.create("div", "er-search");
                set(&search, "role", "search");
                let symbol = self.create("span", "er-icon");
                symbol.set_inner_html(&svg(icon(IconName::Search)));
                append(&search, &symbol);
                let input = self.create("input", "er-input");
                set(&input, "type", "search");
                set(&input, "enterkeyhint", "search");
                set(&input, "autocomplete", "off");
                append(&search, &input);
                // The style sheet hides it while there is no text.
                append(
                    &search,
                    &self.icon_button("er-clear", "Clear search", CLOSE),
                );
                search
            }
            Widget::Image { .. } => {
                let image = self.create("img", "");
                // Only when it is almost visible, and without stopping the page.
                set(&image, "loading", "lazy");
                set(&image, "decoding", "async");
                image
            }
            Widget::Video { .. } => {
                let video = self.create("video", "er-video");
                set(&video, "controls", "");
                // Safari on an iPhone would open it in full screen.
                set(&video, "playsinline", "");
                // The length and the first picture, and not the whole file.
                set(&video, "preload", "metadata");
                video
            }
            Widget::Toggle { .. } => {
                let label = self.create("label", "er-toggle");
                append(&label, &self.create("span", "er-toggle-label"));
                let switch = self.create("input", "er-switch");
                set(&switch, "type", "checkbox");
                set(&switch, "role", "switch");
                append(&label, &switch);
                label
            }
            Widget::Checkbox { .. } => {
                let label = self.create("label", "er-check");
                let checkbox = self.create("input", "er-checkbox");
                set(&checkbox, "type", "checkbox");
                append(&label, &checkbox);
                append(&label, &self.create("span", "er-toggle-label"));
                label
            }
            Widget::Stepper { .. } => {
                let stepper = self.create("div", "er-stepper");
                append(&stepper, &self.create("span", "er-toggle-label"));
                let less = self.icon_button("er-step er-less", "Less", LESS);
                let input = self.create("input", "er-number");
                set(&input, "type", "number");
                set(&input, "inputmode", "numeric");
                let more = self.icon_button("er-step er-more", "More", icon(IconName::Add));
                for button in [&less, &more] {
                    // The arrow keys do the same in the field.
                    set(button, "tabindex", "-1");
                }
                for part in [&less, &input, &more] {
                    append(&stepper, part);
                }
                stepper
            }
            Widget::Card { .. } => {
                let card = self.create("div", "er-card");
                // Above the content, because a button can't have every kind of content.
                let press = self.create("button", "er-card-press");
                set(&press, "type", "button");
                append(&card, &press);
                card
            }
            Widget::Accordion => self.create("div", "er-accordion"),
            Widget::Section { .. } => {
                let section = self.create("details", "er-section");
                let title = self.create("summary", "er-section-title");
                append(&title, &self.create("span", "er-section-label"));
                let arrow = self.create("span", "er-icon");
                arrow.set_inner_html(&svg(icon(IconName::Expand)));
                append(&title, &arrow);
                append(&section, &title);
                append(&section, &self.create("div", "er-section-body"));
                section
            }
            Widget::Animated { .. } => self.create("div", "er-animated"),
            Widget::Grid { .. } => self.create("div", "er-grid"),
            Widget::Cell { .. } => self.create("div", "er-cell"),
            Widget::Sheet => {
                let sheet = self.create("dialog", "er-sheet");
                // A click outside of it is a "cancel" event too.
                set(&sheet, "closedby", "any");
                append(&sheet, &self.icon_button("er-close", "Close", CLOSE));
                sheet
            }
            Widget::Alert { .. } => {
                let alert = self.create("dialog", "er-alert");
                set(&alert, "role", "alertdialog");
                append(&alert, &self.create("h2", "er-alert-title"));
                append(&alert, &self.create("p", "er-alert-message"));
                let actions = self.create("div", "er-actions");
                let close = self.create("button", "er-button er-close");
                set(&close, "type", "button");
                append(&actions, &close);
                append(&alert, &actions);
                alert
            }
        }
    }

    /// A label above the input, and a place for an error below it.
    fn labelled(&self, input: &Element) -> Element {
        let field = self.create("div", "er-field");
        append(&field, &self.create("label", "er-field-label"));
        append(&field, input);
        let error = self.create("div", "er-error");
        // Read when it appears, after what the user is typing.
        set(&error, "aria-live", "polite");
        append(&field, &error);
        field
    }

    /// Two fields for a day in a group, because browsers have none for both.
    fn date_range(&self) -> Element {
        let group = self.create("fieldset", "er-range");
        append(&group, &self.create("legend", "er-field-label"));
        let days = self.create("div", "er-range-days");
        for end in ["first", "last"] {
            let field = self.create("label", "er-field");
            append(&field, &self.create("span", "er-field-label"));
            let input = self.create("input", "er-input");
            set(&input, "type", "date");
            set(&input, "data-end", end);
            append(&field, &input);
            append(&days, &field);
        }
        append(&group, &days);
        let error = self.create("div", "er-error");
        set(&error, "aria-live", "polite");
        append(&group, &error);
        group
    }

    fn field(&self, multiline: bool) -> Element {
        if multiline {
            let area = self.create("textarea", "er-input");
            set(&area, "rows", "3");
            area
        } else {
            let input = self.create("input", "er-input");
            set(&input, "type", "text");
            input
        }
    }

    fn icon_button(&self, class: &str, label: &str, icon: &str) -> Element {
        let button = self.create("button", class);
        set(&button, "type", "button");
        set(&button, "aria-label", label);
        button.set_inner_html(&svg(icon));
        button
    }

    fn add_row_buttons(&self, row: &Element, buttons: &RowButtons) {
        for (index, action) in buttons.actions.iter().enumerate() {
            let button = self.icon_button("er-row-button", &action.label, icon(action.icon));
            set(&button, "data-action", &index.to_string());
            add_row_button(row, &button, &index.to_string());
        }
        if buttons.deletable {
            let class = "er-row-button er-delete";
            let button = self.icon_button(class, "Delete", icon(IconName::Delete));
            add_row_button(row, &button, "delete");
        }
    }

    /// Show what the widget says. `old` is what the element shows now.
    fn paint(&self, element: &Element, widget: &Widget, old: Option<&Widget>) {
        match widget {
            Widget::Plugin { input, web, .. } => (web.update)(input, element),
            // Text goes in as text and never as HTML.
            Widget::Text { value, style } => {
                paint_text(element, value, *style);
            }
            Widget::DateText { value, style } => {
                paint_text(element, &dates::date_text(*value), *style);
                set(element, "datetime", &value.to_string());
            }
            Widget::TimeText { value, style } => {
                paint_text(element, &dates::time_text(*value), *style);
                set(element, "datetime", &value.to_string());
            }
            Widget::Button {
                label,
                icon,
                style,
                disabled,
            } => {
                element.set_class_name(match style {
                    ButtonStyle::Standard => "er-button",
                    ButtonStyle::Primary => "er-button er-primary",
                    ButtonStyle::Destructive => "er-button er-destructive",
                });
                set(element, "aria-label", label);
                element
                    .toggle_attribute_with_force("disabled", *disabled)
                    .expect("the attribute name is valid");
                self.paint_label(&part(element, "er-label"), label, *icon);
            }
            Widget::TextField {
                label,
                value,
                multiline,
                kind,
                error,
                suggestions,
            } => {
                let mut input = part(element, "er-input");
                if matches!(old, Some(Widget::TextField { multiline: old, .. }) if old != multiline)
                {
                    let new = self.field(*multiline);
                    input
                        .replace_with_with_node_1(&new)
                        .expect("the field is on screen");
                    input = new;
                }
                set_kind(&input, *kind, *multiline);
                paint_labelled(element, &input, label, error.as_deref());
                set_value(&input, value);
                let shown = match old {
                    Some(Widget::TextField { suggestions, .. }) => suggestions.as_ref(),
                    _ => None,
                };
                self.paint_suggestions(element, &input, label, suggestions.as_ref(), shown);
            }
            Widget::Search { label, value } => {
                let input = part(element, "er-input");
                set(&input, "placeholder", label);
                set(&input, "aria-label", label);
                set_value(&input, value);
            }
            Widget::Icon { name, label } => {
                element.set_inner_html(&svg(icon(*name)));
                if label.is_empty() {
                    set(element, "aria-hidden", "true");
                } else {
                    let _ = element.remove_attribute("aria-hidden");
                    set(element, "role", "img");
                    set(element, "aria-label", label);
                }
            }
            Widget::List { .. } => {
                // New rows get their buttons in `mount`.
                let buttons = RowButtons::of(widget).expect("it is a list");
                for row in children(element) {
                    for button in children(&row).collect::<Vec<_>>() {
                        if button.matches(".er-row-button").is_ok_and(|yes| yes) {
                            button.remove();
                        }
                    }
                    self.add_row_buttons(&row, &buttons);
                }
            }
            Widget::Screen { title } => {
                part(&part(element, "er-header"), "er-title").set_text_content(Some(title));
            }
            Widget::Row { gap, align } | Widget::Column { gap, align } => {
                set(element, "data-gap", gap_name(*gap));
                set(
                    element,
                    "data-align",
                    match align {
                        Align::Start => "start",
                        Align::Center => "center",
                        Align::End => "end",
                    },
                );
            }
            Widget::Image {
                source,
                label,
                size,
            } => {
                let is_same =
                    matches!(old, Some(Widget::Image { source: old, .. }) if old == source);
                if !is_same {
                    set(element, "src", &source.url());
                }
                set(element, "alt", label);
                let (class, style) = match size {
                    ImageSize::Small => ("er-image er-small", String::new()),
                    ImageSize::Medium => ("er-image er-medium", String::new()),
                    ImageSize::Wide { width, height } => {
                        ("er-image", format!("aspect-ratio: {width} / {height}"))
                    }
                };
                element.set_class_name(class);
                set(element, "style", &style);
            }
            Widget::Video {
                url,
                label,
                width,
                height,
            } => {
                let is_same = matches!(old, Some(Widget::Video { url: old, .. }) if old == url);
                if !is_same {
                    set(element, "src", url);
                }
                set(element, "aria-label", label);
                set(
                    element,
                    "style",
                    &format!("aspect-ratio: {width} / {height}"),
                );
            }
            Widget::Toggle { label, on } => {
                part(element, "er-toggle-label").set_text_content(Some(label));
                let switch = part(element, "er-switch");
                switch.unchecked_ref::<HtmlInputElement>().set_checked(*on);
            }
            Widget::Checkbox { label, on } => {
                part(element, "er-toggle-label").set_text_content(Some(label));
                let checkbox = part(element, "er-checkbox");
                checkbox
                    .unchecked_ref::<HtmlInputElement>()
                    .set_checked(*on);
            }
            Widget::Stepper {
                label,
                value,
                min,
                max,
                compact,
            } => {
                let text = part(element, "er-toggle-label");
                text.set_text_content(Some(label));
                set_hidden(&text, *compact);
                let input = part(element, "er-number");
                set(&input, "aria-label", label);
                set(&input, "min", &min.to_string());
                set(&input, "max", &max.to_string());
                let input = input.unchecked_ref::<HtmlInputElement>();
                // Not if it is only written in another way, such as "05".
                if input.value().parse() != Ok(*value) {
                    input.set_value(&value.to_string());
                }
                for (class, is_last) in [
                    ("er-step er-less", value <= min),
                    ("er-step er-more", value >= max),
                ] {
                    let button = part(element, class);
                    button
                        .toggle_attribute_with_force("disabled", is_last)
                        .expect("the name is valid");
                }
            }
            Widget::DatePicker {
                label,
                value,
                min,
                max,
                error,
            } => {
                let input = part(element, "er-input");
                paint_limits(&input, *min, *max);
                paint_picker(&input, value.map(|date| date.to_string()));
                paint_labelled(element, &input, label, error.as_deref());
            }
            Widget::DateRangePicker {
                label,
                names,
                value,
                min,
                max,
                error,
            } => {
                part(element, "er-field-label").set_text_content(Some(label));
                let first = value.map(|days| days.first);
                let last = value.map(|days| days.last);
                let ends = [(first, *min), (last, first.max(*min))];
                let fields = part(element, "er-range-days");
                for ((field, name), (value, min)) in children(&fields).zip(names).zip(ends) {
                    part(&field, "er-field-label").set_text_content(Some(name));
                    let input = part(&field, "er-input");
                    paint_limits(&input, min, *max);
                    paint_picker(&input, value.map(|date| date.to_string()));
                    paint_error(element, &input, error.as_deref());
                }
            }
            Widget::TimePicker {
                label,
                value,
                error,
            } => {
                let input = part(element, "er-input");
                paint_picker(&input, value.map(|time| time.to_string()));
                paint_labelled(element, &input, label, error.as_deref());
            }
            Widget::Select {
                label,
                options,
                selected,
                error,
            } => {
                let select = part(element, "er-input");
                // New options would close the menu while it is open.
                if !matches!(old, Some(Widget::Select { options: old, .. }) if old == options) {
                    select.set_text_content(None);
                    for option in options {
                        let item = self.create("option", "");
                        item.set_text_content(Some(option));
                        append(&select, &item);
                    }
                }
                let index = selected.and_then(|index| i32::try_from(index).ok());
                select
                    .unchecked_ref::<HtmlSelectElement>()
                    .set_selected_index(index.unwrap_or(-1));
                paint_labelled(element, &select, label, error.as_deref());
            }
            Widget::MultiSelect {
                label,
                options,
                selected,
                error,
            } => {
                let menu = part(element, "er-menu");
                let list = part(&menu, "er-options");
                // The same elements, so that the focus stays while the user chooses.
                if !matches!(old, Some(Widget::MultiSelect { options: old, .. }) if old == options)
                {
                    list.set_text_content(None);
                    for (index, option) in options.iter().enumerate() {
                        let item = self.create("label", "er-check");
                        let checkbox = self.create("input", "er-checkbox");
                        set(&checkbox, "type", "checkbox");
                        set(&checkbox, "data-index", &index.to_string());
                        append(&item, &checkbox);
                        let text = self.create("span", "");
                        text.set_text_content(Some(option));
                        append(&item, &text);
                        append(&list, &item);
                    }
                }
                for (index, item) in children(&list).enumerate() {
                    let checkbox = part(&item, "er-checkbox");
                    checkbox
                        .unchecked_ref::<HtmlInputElement>()
                        .set_checked(selected.contains(&index));
                }
                let names: Vec<_> = selected.iter().map(|index| &*options[*index]).collect();
                let summary = part(&menu, "er-input");
                summary.set_text_content(Some(&names.join(", ")));
                paint_labelled(element, &summary, label, error.as_deref());
                // A label belongs only to inputs, so say it in another way. What is chosen
                // is read after it.
                let title = part(element, "er-field-label");
                let _ = title.remove_attribute("for");
                title.set_id(&format!("{}-label", summary.id()));
                let names = format!("{} {}", title.id(), summary.id());
                set(&summary, "aria-labelledby", &names);
                set(&list, "aria-label", label);
            }
            Widget::Card { press } => {
                let button = part(element, "er-card-press");
                set_hidden(&button, press.is_none());
                set(&button, "aria-label", press.as_deref().unwrap_or(""));
            }
            Widget::Section { title, open } => {
                let summary = part(element, "er-section-title");
                part(&summary, "er-section-label").set_text_content(Some(title));
                let _ = element.toggle_attribute_with_force("open", *open);
            }
            Widget::Animated { transition } => {
                let name = match transition {
                    Transition::Fade => "fade",
                    Transition::Slide => "slide",
                    Transition::Scale => "scale",
                };
                set(element, "data-transition", name);
            }
            Widget::Grid { columns, gap } => {
                set(element, "data-gap", gap_name(*gap));
                set(element, "style", &format!("--er-columns: {columns}"));
            }
            Widget::Cell { columns } => {
                // More than the grid has would add columns to it.
                let style = format!("grid-column: span min({columns}, var(--er-columns))");
                set(element, "style", &style);
            }
            Widget::Alert {
                title,
                message,
                close,
            } => {
                set(element, "aria-label", title);
                part(element, "er-alert-title").set_text_content(Some(title));
                part(element, "er-alert-message").set_text_content(Some(message));
                let actions = part(element, "er-actions");
                part(&actions, "er-button er-close").set_text_content(Some(close));
            }
            // `show_tabs`, `show_navigations` and `show_dialogs` do the rest.
            Widget::Accordion
            | Widget::Tabs { .. }
            | Widget::Tab { .. }
            | Widget::Navigation
            | Widget::Toolbar
            | Widget::Sheet => {}
        }
    }

    fn paint_suggestions(
        &self,
        field: &Element,
        input: &Element,
        label: &str,
        new: Option<&Vec<String>>,
        old: Option<&Vec<String>>,
    ) {
        let list = part(field, "er-suggestions");
        if new != old {
            list.set_text_content(None);
            for (index, text) in new.into_iter().flatten().enumerate() {
                let option = self.create("li", "");
                option.set_id(&format!("{}-{index}", input.id()));
                set(&option, "role", "option");
                set(&option, "data-index", &index.to_string());
                option.set_text_content(Some(text));
                append(&list, &option);
            }
        }
        if new.is_some() {
            list.set_id(&format!("{}-list", input.id()));
            set(&list, "aria-label", label);
            set(input, "role", "combobox");
            set(input, "aria-autocomplete", "list");
            set(input, "aria-controls", &list.id());
            // The browser's own suggestions would cover ours.
            set(input, "autocomplete", "off");
        } else {
            for name in [
                "role",
                "aria-autocomplete",
                "aria-controls",
                "aria-expanded",
            ] {
                let _ = input.remove_attribute(name);
            }
        }
        if new.is_some() {
            if new != old {
                let _ = input.remove_attribute("aria-activedescendant");
            }
            popup::update(input, &list);
        }
    }

    fn paint_label(&self, element: &Element, label: &str, name: Option<IconName>) {
        element.set_text_content(None);
        if let Some(name) = name {
            let symbol = self.create("span", "er-icon");
            symbol.set_inner_html(&svg(icon(name)));
            append(element, &symbol);
        }
        let text = self.create("span", "");
        text.set_text_content(Some(label));
        append(element, &text);
    }

    /// Returns whether this is another tab than before.
    pub fn select_tab(&mut self, tabs: NodeId, index: usize) -> bool {
        match self.views.get_mut(&tabs).map(|view| &mut view.widget) {
            // Rust assumes that the tab is selected until it says otherwise.
            Some(Widget::Tabs { selected }) => std::mem::replace(selected, index) != index,
            _ => false,
        }
    }

    /// Returns whether the browser opened or closed the section, and not we.
    pub fn toggle_section(&mut self, section: NodeId, now: bool) -> bool {
        match self.views.get_mut(&section).map(|view| &mut view.widget) {
            // Rust assumes that the section is like this until it says otherwise.
            Some(Widget::Section { open, .. }) => std::mem::replace(open, now) != now,
            _ => false,
        }
    }

    /// The number that is one less or one more than what is shown.
    pub fn step(&self, stepper: NodeId, by: i32) -> Option<i32> {
        match &self.views.get(&stepper)?.widget {
            Widget::Stepper {
                value, min, max, ..
            } => Some(value.saturating_add(by).clamp(*min, *max)),
            _ => None,
        }
    }

    /// Whether the user can choose this number.
    pub fn allows(&self, stepper: NodeId, number: Option<i32>) -> bool {
        let widget = self.views.get(&stepper).map(|view| &view.widget);
        matches!(
            (widget, number),
            (Some(Widget::Stepper { min, max, .. }), Some(number))
                if (*min..=*max).contains(&number)
        )
    }

    /// Show the number, or what it was if `now` is not possible. Returns whether it is new.
    pub fn set_number(&mut self, stepper: NodeId, now: Option<i32>) -> bool {
        let Some(view) = self.views.get_mut(&stepper) else {
            return false;
        };
        let mut is_new = false;
        if let Widget::Stepper {
            value, min, max, ..
        } = &mut view.widget
        {
            if let Some(now) = now.filter(|now| (*min..=*max).contains(now)) {
                // Rust assumes that the field shows this until it says otherwise.
                is_new = std::mem::replace(value, now) != now;
            }
        }
        let view = self.view(stepper);
        self.paint(&view.element, &view.widget, None);
        is_new
    }

    /// The user wrote or chose `text` in the field for a day or a time. Returns what to tell
    /// the app, if it is new and the user can choose it.
    pub fn pick(
        &mut self,
        picker: NodeId,
        input: &HtmlInputElement,
        is_left: bool,
    ) -> Option<Action> {
        let text = input.value();
        let action = match &mut self.views.get_mut(&picker)?.widget {
            Widget::DatePicker {
                value, min, max, ..
            } => possible_date(&text, *min, *max, is_left)
                // Rust assumes that the field shows this until it says otherwise.
                .filter(|date| value.replace(*date) != Some(*date))
                .map(|date| Action::PickDate { date }),
            Widget::DateRangePicker {
                value, min, max, ..
            } => possible_date(&text, *min, *max, is_left)
                .and_then(|date| {
                    let shown = value.unwrap_or(Days {
                        first: date,
                        last: date,
                    });
                    if input.get_attribute("data-end").as_deref() == Some("last") {
                        (shown.first <= date).then_some(Days {
                            first: shown.first,
                            last: date,
                        })
                    } else {
                        // Moves the last day too, but not while the user is still writing.
                        (is_left || date <= shown.last).then(|| Days {
                            first: date,
                            last: date.max(shown.last),
                        })
                    }
                })
                .filter(|days| value.replace(*days) != Some(*days))
                .map(|Days { first, last }| Action::PickDates { first, last }),
            Widget::TimePicker { value, .. } => text
                .parse()
                .ok()
                .filter(|time| value.replace(*time) != Some(*time))
                .map(|time| Action::PickTime { time }),
            _ => None,
        };
        // Rust sends no patch if it agrees, but the field can only be cleared before the first
        // choice.
        if is_left || action.is_some() {
            let view = self.view(picker);
            self.paint(&view.element, &view.widget, None);
        }
        action
    }

    /// Show that an option of a menu for several choices is chosen, or no longer.
    pub fn toggle_option(&mut self, menu: NodeId, index: usize) {
        let Some(view) = self.views.get_mut(&menu) else {
            return;
        };
        let old = view.widget.clone();
        // Rust assumes that the menu shows this until it says otherwise.
        if let Widget::MultiSelect { selected, .. } = &mut view.widget {
            match selected.binary_search(&index) {
                Ok(place) => {
                    selected.remove(place);
                }
                Err(place) => selected.insert(place, index),
            }
        }
        let view = self.view(menu);
        self.paint(&view.element, &view.widget, Some(&old));
    }

    fn show_tabs(&self) {
        for &id in &self.tabs {
            let view = self.view(id);
            let Widget::Tabs { selected } = view.widget else {
                continue;
            };
            let bar = part(&view.element, "er-bar");
            let mut count = 0;
            for (index, panel) in children(&part(&view.element, "er-panels")).enumerate() {
                set_hidden(&panel, index != selected);
                let Some(Widget::Tab { title, icon, badge }) =
                    self::id(&panel).map(|id| &self.view(id).widget)
                else {
                    continue;
                };
                // Keep the buttons, because one of them may have the focus.
                let button = bar.children().item(count).unwrap_or_else(|| {
                    let button = self.create("button", "er-tab");
                    set(&button, "type", "button");
                    append(&bar, &button);
                    button
                });
                count += 1;
                let badge = match badge {
                    0 => String::new(),
                    1..=999 => badge.to_string(),
                    _ => "999+".into(),
                };
                if button.text_content() != Some(format!("{title}{badge}")) {
                    self.paint_label(&button, title, Some(*icon));
                    if badge.is_empty() {
                        let _ = button.remove_attribute("aria-label");
                    } else {
                        set(&button, "aria-label", &format!("{title}, {badge}"));
                        let mark = self.create("span", "er-badge");
                        mark.set_text_content(Some(&badge));
                        append(&button, &mark);
                    }
                }
                set(&button, "data-tab", &index.to_string());
                if index == selected {
                    set(&button, "aria-current", "page");
                } else {
                    let _ = button.remove_attribute("aria-current");
                }
            }
            while let Some(extra) = bar.children().item(count) {
                extra.remove();
            }
        }
    }

    fn show_navigations(&self) {
        for &id in &self.navigations {
            let element = &self.view(id).element;
            let count = element.child_element_count() as usize;
            for (index, screen) in children(element).enumerate() {
                set_hidden(&screen, index + 1 != count);
                let back = part(&part(&screen, "er-header"), "er-back");
                set_hidden(&back, index == 0);
            }
        }
    }

    /// Dialogs are in front of everything, so only those of the visible screen are open.
    fn show_dialogs(&self) {
        for &id in &self.dialogs {
            let element = &self.view(id).element;
            let dialog: &HtmlDialogElement = element.unchecked_ref();
            let is_visible = matches!(element.closest("[hidden]"), Ok(None));
            if is_visible && !dialog.open() {
                dialog.show_modal().expect("the dialog is in the page");
            } else if !is_visible && dialog.open() {
                dialog.close();
            }
        }
    }

    /// Whether we closed the dialog and not the browser.
    pub fn was_closed(&self, dialog: &Element) -> bool {
        id(dialog).is_none_or(|id| !self.dialogs.contains(&id))
            || !matches!(dialog.closest("[hidden]"), Ok(None))
            || dialog.has_attribute("open")
    }

    fn visible_navigation(&self) -> Option<(NodeId, &Element)> {
        self.navigations
            .iter()
            .map(|&id| (id, &self.view(id).element))
            .rfind(|(_, element)| matches!(element.closest("[hidden]"), Ok(None)))
    }

    fn visible_screen(&self) -> Option<NodeId> {
        // A screen doesn't have to be in a navigation.
        let screen = self
            .document
            .query_selector(".er-screen:not([hidden], [hidden] *)");
        id(&screen.expect("the selector is valid")?)
    }

    pub fn root(&self) -> Option<NodeId> {
        id(&self.document.body()?.first_element_child()?)
    }

    /// The navigation that the user sees, and how many screens can be closed.
    pub fn screens_above_root(&self) -> Option<(NodeId, usize)> {
        let (id, navigation) = self.visible_navigation()?;
        let screens = navigation.child_element_count() as usize;
        Some((id, screens.saturating_sub(1)))
    }

    /// If the user sees another screen now, set the title, the scroll position and the
    /// focus.
    fn arrive(&self, before: Option<NodeId>) {
        let Some(id) = self.visible_screen() else {
            return;
        };
        let View {
            widget, element, ..
        } = self.view(id);
        if let Widget::Screen { title } = widget {
            self.document.set_title(title);
        }
        if before == Some(id) {
            return;
        }
        let place = self.places.get(&id);
        element.set_scroll_top(place.map_or(0, |place| place.scroll));

        // Don't take the focus on the first screen, or from the tab bar.
        let is_lost = self.document.active_element().is_none_or(|active| {
            active.tag_name() == "BODY" || !matches!(active.closest("[hidden]"), Ok(None))
        });
        if before.is_some() && is_lost {
            let last = place
                .and_then(|place| place.focus.clone())
                .filter(|element| element.is_connected());
            let title = part(&part(element, "er-header"), "er-title");
            focus(Some(&last.unwrap_or(title)));
        }
    }
}

/// Whether the user asked for less movement.
fn reduces_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

fn add_row_button(row: &Element, button: &Element, name: &str) {
    if let Some(content) = row.first_element_child() {
        // Reads as "Delete", and then the row.
        if let Some(id) = content.get_attribute(ID) {
            button.set_id(&format!("er-{name}-{id}"));
            content.set_id(&format!("er-row-{id}"));
            let names = format!("{} {}", button.id(), content.id());
            set(button, "aria-labelledby", &names);
        }
    }
    append(row, button);
}

fn paint_text(element: &Element, text: &str, style: TextStyle) {
    element.set_text_content(Some(text));
    element.set_class_name(match style {
        TextStyle::Title => "er-text er-text-title",
        TextStyle::Headline => "er-text er-text-headline",
        TextStyle::Body => "er-text",
        TextStyle::Caption => "er-text er-text-caption",
    });
    if style == TextStyle::Title {
        set(element, "role", "heading");
        set(element, "aria-level", "2");
    } else {
        let _ = element.remove_attribute("role");
        let _ = element.remove_attribute("aria-level");
    }
}

/// The day in the field, if the user can choose it.
fn possible_date(text: &str, min: Option<Date>, max: Option<Date>, is_left: bool) -> Option<Date> {
    text.parse()
        .ok()
        // While the user writes 2026, the year is 2, 20 and 202 first.
        .filter(|date: &Date| is_left || date.year() >= 1000)
        .filter(|date| min.is_none_or(|min| min <= *date))
        .filter(|date| max.is_none_or(|max| *date <= max))
}

fn paint_limits(input: &Element, min: Option<Date>, max: Option<Date>) {
    if let Some(min) = min {
        set(input, "min", &min.to_string());
    } else {
        let _ = input.remove_attribute("min");
    }
    // Without a last day, the year could have six digits.
    set(input, "max", &max.unwrap_or(Date::MAX).to_string());
}

/// Show the day or the time in the browser's own field.
fn paint_picker(input: &Element, value: Option<String>) {
    // Then the browser has no button to clear it, which the app could not know about.
    input
        .toggle_attribute_with_force("required", value.is_some())
        .expect("the name is valid");
    let input = input.unchecked_ref::<HtmlInputElement>();
    let value = value.unwrap_or_default();
    // Setting the same value would move the cursor back to the first part.
    if input.value() != value {
        input.set_value(&value);
    }
}

const fn gap_name(gap: Gap) -> &'static str {
    match gap {
        Gap::None => "none",
        Gap::Small => "small",
        Gap::Standard => "standard",
        Gap::Large => "large",
    }
}

fn paint_labelled(field: &Element, input: &Element, label: &str, error: Option<&str>) {
    let id = field.get_attribute(ID).expect("every node has an id");
    input.set_id(&format!("er-input-{id}"));
    let title = part(field, "er-field-label");
    title.set_text_content(Some(label));
    set(&title, "for", &input.id());
    paint_error(field, input, error);
}

/// Say below what is in `field` that the input has an error, or that it has none.
fn paint_error(field: &Element, input: &Element, error: Option<&str>) {
    let id = field.get_attribute(ID).expect("every node has an id");
    let problem = part(field, "er-error");
    problem.set_id(&format!("er-error-{id}"));
    let text = error.unwrap_or("");
    if problem.text_content().as_deref() != Some(text) {
        problem.set_text_content(Some(text));
    }
    if error.is_some() {
        set(input, "aria-invalid", "true");
        set(input, "aria-describedby", &problem.id());
    } else {
        let _ = input.remove_attribute("aria-invalid");
        let _ = input.remove_attribute("aria-describedby");
    }
}

/// The keyboard of a phone, and what the browser can fill in. The type of the input stays
/// "text", because an "email" input hides spaces from the app and has no cursor position.
fn set_kind(input: &Element, kind: FieldKind, multiline: bool) {
    let (keyboard, autocomplete) = match kind {
        FieldKind::Text => (None, None),
        FieldKind::Name => (None, Some("name")),
        FieldKind::Email => (Some("email"), Some("email")),
        FieldKind::Phone => (Some("tel"), Some("tel")),
        // Only a field with several lines can hold a whole address.
        FieldKind::Address if multiline => (None, Some("street-address")),
        FieldKind::Address => (None, Some("address-line1")),
        FieldKind::Number => (Some("decimal"), None),
    };
    let capitals = match kind {
        FieldKind::Name => Some("words"),
        FieldKind::Email => Some("none"),
        _ => None,
    };
    let spelling = matches!(kind, FieldKind::Name | FieldKind::Email).then_some("false");
    for (name, value) in [
        ("inputmode", keyboard),
        ("autocomplete", autocomplete),
        ("autocapitalize", capitals),
        ("spellcheck", spelling),
    ] {
        if let Some(value) = value {
            set(input, name, value);
        } else {
            let _ = input.remove_attribute(name);
        }
    }
}

/// Put the cursor behind the text.
pub fn go_to_end(input: &Element) {
    if let Some(input) = input.dyn_ref::<HtmlInputElement>() {
        let end = u32::try_from(input.value().encode_utf16().count()).unwrap_or(u32::MAX);
        let _ = input.set_selection_range(end, end);
    }
}

/// Change the text of a field only if it is different, and keep the cursor.
fn set_value(field: &Element, value: &str) {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        if input.value() != value {
            let cursor = input.selection_end().ok().flatten();
            input.set_value(value);
            if let Some(cursor) = cursor {
                let _ = input.set_selection_range(cursor, cursor);
            }
        }
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        if area.value() != value {
            let cursor = area.selection_end().ok().flatten();
            area.set_value(value);
            if let Some(cursor) = cursor {
                let _ = area.set_selection_range(cursor, cursor);
            }
        }
    }
}

const BACK: &str = "M15 5l-7 7 7 7";
const LESS: &str = "M5 12h14";
const CLOSE: &str = "M6 6l12 12M18 6L6 18";

/// The lines of an icon, in a square of 24.
const fn icon(name: IconName) -> &'static str {
    match name {
        IconName::Add => "M12 5v14M5 12h14",
        IconName::Cart => "M3 4h2l2.5 11h10l2-8H6M9 19h.01M16 19h.01",
        IconName::Collapse => "M6 15l6-6 6 6",
        IconName::Delete => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
        IconName::Edit => "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3",
        IconName::Expand => "M6 9l6 6 6-6",
        IconName::Filter => "M4 7h16M7 12h10M10 17h4",
        IconName::List => "M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01",
        IconName::Note => "M5 4h14v16H5zM9 9h6M9 13h6",
        IconName::Search => "M11 5a6 6 0 100 12 6 6 0 000-12zM15.5 15.5L20 20",
        IconName::Settings => "M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4",
        IconName::Star => "M12 4l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8z",
    }
}

fn svg(path: &str) -> String {
    format!(
        r#"<svg class="er-symbol" viewBox="0 0 24 24" aria-hidden="true"><path d="{path}"/></svg>"#
    )
}
