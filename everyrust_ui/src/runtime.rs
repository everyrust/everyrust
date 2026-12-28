use everyrust_core::{
    App, Core, Request, ResolveError, capability::Operation, macros::effect,
    render::RenderOperation,
};
use everyrust_db::DatabaseOperation;
use everyrust_http::protocol::HttpRequest;
use everyrust_kv::KeyValueOperation;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::date::{ClockOperation, Date, Days, Time};
use crate::diff::{Mounted, NodeId, Patch, Tree};
use crate::message::MessageOperation;
use crate::node::{Handler, Node, Widget};
use crate::plugin::PluginOperation;
use crate::secure::SecureStorageOperation;

/// What an app can ask for: a UI update, an HTTP request, stored data, a secret, a database, the
/// date and time, a short message, or the work of a [`plugin`](crate::plugin).
#[effect]
#[derive(Debug)]
pub enum UiEffect {
    Render(RenderOperation),
    Http(HttpRequest),
    Storage(KeyValueOperation),
    SecureStorage(SecureStorageOperation),
    Database(DatabaseOperation),
    Clock(ClockOperation),
    Message(MessageOperation),
    Plugin(PluginOperation),
}

/// Something the user did, reported by the renderer.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct UiEvent {
    pub node: NodeId,
    pub action: Action,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    /// A button was pressed.
    Press,
    /// The text of a field is now `text`.
    Change { text: String },
    /// The tab, option or suggestion at `index` was chosen. In a menu for several
    /// options, it was chosen or is no longer.
    Select { index: usize },
    /// The user went back, and `depth` screens above the root are left.
    Back { depth: usize },
    /// The user deleted the row with the id `row`.
    Delete { row: NodeId },
    /// The button at `index` was pressed for the row with the id `row`.
    RowAction { row: NodeId, index: usize },
    /// The switch is now on or off, or the section is open or closed.
    Toggle { on: bool },
    /// The number is now `value`.
    Step { value: i32 },
    /// The user chose this day.
    PickDate { date: Date },
    /// The user chose these days.
    PickDates { first: Date, last: Date },
    /// The user chose this time.
    PickTime { time: Time },
    /// The user wants to close a sheet or an alert.
    Close,
    /// The window is now this wide. The renderer sends it to the root node, and
    /// [`Host`](crate::Host) handles it.
    Resize { width: u32 },
    /// The app is now on screen, or no longer. It goes the same way as [`Resize`](Self::Resize).
    Phase { foreground: bool },
    /// The device now has a network, or no longer. It goes the same way as
    /// [`Resize`](Self::Resize).
    Online { online: bool },
    /// A link opened the app. It goes the same way as [`Resize`](Self::Resize).
    Link { url: String },
    /// The platform gives the app time for its work in the background with this name, such as
    /// with `everyrust_background`. It goes the same way as [`Resize`](Self::Resize).
    Background { name: String },
    /// The time for the work with this name is over. It goes the same way as
    /// [`Resize`](Self::Resize).
    BackgroundEnded { name: String },
    /// The view of a plugin says what the user did, in JSON.
    Plugin { output: String },
}

#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UiError {
    /// The node is no longer on screen. This is normal if the user acts on it
    /// while it is being removed.
    #[error("node {0} is not in the UI tree")]
    UnknownNode(NodeId),
    #[error("node {0} does not support the action")]
    UnsupportedAction(NodeId),
    #[error("no effect with the id {0} waits for a result")]
    UnknownEffect(u64),
    #[error("could not read the event: {0}")]
    InvalidEvent(String),
}

/// What the app wants after it handled an event.
#[derive(Debug)]
pub struct Update<Effect> {
    /// Changes for the renderer to apply.
    pub patches: Vec<Patch>,
    /// Effects the app asked for, for the host to handle.
    pub effects: Vec<Effect>,
}

/// Runs an app whose view is a tree of [`Node`]s.
pub struct UiRuntime<A: App> {
    core: Core<A>,
    tree: Tree<A::Event>,
}

impl<A> Default for UiRuntime<A>
where
    A: App + Default,
    A::Model: Default,
{
    fn default() -> Self {
        Self::new(Core::new())
    }
}

impl<A: App> UiRuntime<A> {
    #[must_use]
    pub fn new(core: Core<A>) -> Self {
        Self {
            core,
            tree: Tree::default(),
        }
    }

    /// The app's core, for a host that resolves effects. Call
    /// [`refresh`](Self::refresh) after you change the model through it.
    pub const fn core(&self) -> &Core<A> {
        &self.core
    }

    pub(crate) const fn tree(&self) -> &Tree<A::Event> {
        &self.tree
    }
}

impl<A> UiRuntime<A>
where
    A: App<ViewModel = Node<<A as App>::Event>>,
{
    /// The whole UI, for a renderer that has nothing on screen yet.
    pub fn start(&mut self) -> Vec<Patch> {
        self.tree.clear();
        self.refresh()
    }

    /// What changed in the UI since the last call.
    pub fn refresh(&mut self) -> Vec<Patch> {
        self.tree.replace(self.core.view())
    }

    /// Send an event to the app that doesn't come from the UI.
    pub fn send(&mut self, event: A::Event) -> Update<A::Effect> {
        let effects = self.core.process_event(event);
        self.update(effects)
    }

    /// Give the app the result of an effect.
    ///
    /// # Errors
    ///
    /// Fails if the request doesn't expect a result.
    pub fn resolve<Op: Operation>(
        &mut self,
        request: &mut Request<Op>,
        output: Op::Output,
    ) -> Result<Update<A::Effect>, ResolveError> {
        let effects = self.core.resolve(request, output)?;
        Ok(self.update(effects))
    }

    fn update(&mut self, effects: Vec<A::Effect>) -> Update<A::Effect> {
        Update {
            patches: self.refresh(),
            effects,
        }
    }

    /// Send a user action to the app.
    ///
    /// # Errors
    ///
    /// Fails if the node is not on screen, or if it can't do the action. The app
    /// does not receive an event in that case.
    // One short arm for each action is easier to read than parts of the match.
    #[allow(clippy::too_many_lines)]
    pub fn dispatch(&mut self, event: UiEvent) -> Result<Update<A::Effect>, UiError> {
        let UiEvent { node: id, action } = event;
        let node = self.tree.find_mut(id).ok_or(UiError::UnknownNode(id))?;

        let event = match (&node.handler, action) {
            (Some(Handler::Press(event)), Action::Press)
            | (Some(Handler::Close(event)), Action::Close) => event(),
            (Some(Handler::Field { change: event, .. }), Action::Change { text }) => {
                // The native field already shows this text. Record that, so that
                // an app that keeps another value gets a patch to correct it.
                if let Widget::TextField { value, .. } | Widget::Search { value, .. } =
                    &mut node.widget
                {
                    value.clone_from(&text);
                }
                event(text)
            }
            (Some(Handler::Select(event)), Action::Select { index }) => {
                match &mut node.widget {
                    Widget::Tabs { selected } => *selected = index,
                    Widget::Select {
                        selected, options, ..
                    } => {
                        if index >= options.len() {
                            return Err(UiError::UnsupportedAction(id));
                        }
                        *selected = Some(index);
                    }
                    _ => {}
                }
                event(index)
            }
            (Some(Handler::MultiSelect(event)), Action::Select { index }) => {
                let Widget::MultiSelect {
                    selected, options, ..
                } = &mut node.widget
                else {
                    return Err(UiError::UnsupportedAction(id));
                };
                if index >= options.len() {
                    return Err(UiError::UnsupportedAction(id));
                }
                match selected.binary_search(&index) {
                    Ok(place) => {
                        selected.remove(place);
                    }
                    Err(place) => selected.insert(place, index),
                }
                event(selected.clone())
            }
            // The field shows the choice only if the app changes the text.
            (
                Some(Handler::Field {
                    choose: Some(event),
                    ..
                }),
                Action::Select { index },
            ) if matches!(
                &node.widget,
                Widget::TextField { suggestions: Some(options), .. } if index < options.len()
            ) =>
            {
                event(index)
            }
            (Some(Handler::Toggle(event)), Action::Toggle { on }) => {
                if let Widget::Toggle { on: shown, .. }
                | Widget::Checkbox { on: shown, .. }
                | Widget::Section { open: shown, .. } = &mut node.widget
                {
                    *shown = on;
                }
                event(on)
            }
            (Some(Handler::Step(event)), Action::Step { value }) => {
                match &mut node.widget {
                    Widget::Stepper {
                        value: shown,
                        min,
                        max,
                        ..
                    } if (*min..=*max).contains(&value) => *shown = value,
                    _ => return Err(UiError::UnsupportedAction(id)),
                }
                event(value)
            }
            (Some(Handler::Date(event)), Action::PickDate { date }) => {
                match &mut node.widget {
                    Widget::DatePicker {
                        value, min, max, ..
                    } if min.is_none_or(|min| min <= date) && max.is_none_or(|max| date <= max) => {
                        *value = Some(date);
                    }
                    _ => return Err(UiError::UnsupportedAction(id)),
                }
                event(date)
            }
            (Some(Handler::Dates(event)), Action::PickDates { first, last }) => {
                match &mut node.widget {
                    Widget::DateRangePicker {
                        value, min, max, ..
                    } if first <= last
                        && min.is_none_or(|min| min <= first)
                        && max.is_none_or(|max| last <= max) =>
                    {
                        *value = Some(Days { first, last });
                    }
                    _ => return Err(UiError::UnsupportedAction(id)),
                }
                event(first..=last)
            }
            (Some(Handler::Time(event)), Action::PickTime { time }) => {
                if let Widget::TimePicker { value, .. } = &mut node.widget {
                    *value = Some(time);
                }
                event(time)
            }
            (Some(Handler::Back(event)), Action::Back { depth }) => event(depth),
            (Some(Handler::Plugin(event)), Action::Plugin { output }) => {
                event(&output).map_err(|error| UiError::InvalidEvent(error.to_string()))?
            }
            (
                Some(Handler::Rows {
                    delete: Some(event),
                    ..
                }),
                Action::Delete { row },
            ) => event(node.key_of(row)?),
            (Some(Handler::Rows { actions, .. }), Action::RowAction { row, index }) => {
                let event = actions.get(index).ok_or(UiError::UnsupportedAction(id))?;
                event(node.key_of(row)?)
            }
            _ => return Err(UiError::UnsupportedAction(id)),
        };

        Ok(self.send(event))
    }
}

impl<Event> Mounted<Event> {
    /// What the app calls the row with the id `row`.
    fn key_of(&self, row: NodeId) -> Result<String, UiError> {
        self.children
            .iter()
            .find(|child| child.id == row)
            .and_then(|child| child.key.clone())
            .ok_or(UiError::UnknownNode(row))
    }
}

#[cfg(test)]
mod tests {
    use everyrust_core::{Command, render::render};

    use super::*;
    use crate::{Button, Column, IconName, List, MultiSelect, Tabs, Text, TextField};

    #[derive(Default)]
    struct Shout;

    #[derive(Clone)]
    enum Event {
        Typed(String),
        Delete(String),
        Clear,
        Tab,
    }

    impl App for Shout {
        type Event = Event;
        type Model = String;
        type ViewModel = Node<Event>;
        type Effect = UiEffect;

        fn update(&self, event: Event, model: &mut String) -> Command<UiEffect, Event> {
            match event {
                Event::Typed(text) => *model = text.to_uppercase(),
                Event::Delete(letter) => *model = model.replace(&letter, ""),
                Event::Clear => model.clear(),
                Event::Tab => {}
            }
            render()
        }

        fn view(&self, model: &String) -> Node<Event> {
            Column::new()
                .child(TextField::new("Name", model, Event::Typed))
                .child(Button::new("Clear", Event::Clear))
                .child(
                    List::new(model.chars(), char::to_string, Text::new).on_delete(Event::Delete),
                )
                .child(
                    Tabs::new(0, |_| Event::Tab)
                        .tab("One", IconName::List, Text::new("1"))
                        .tab("Two", IconName::Note, Text::new("2")),
                )
                .into()
        }
    }

    const FIELD: NodeId = 2;
    const BUTTON: NodeId = 3;
    const LIST: NodeId = 4;
    const TABS: NodeId = 5;

    fn send(ui: &mut UiRuntime<Shout>, node: NodeId, action: Action) -> Vec<Patch> {
        ui.dispatch(UiEvent { node, action }).unwrap().patches
    }

    fn change(text: &str) -> Action {
        Action::Change { text: text.into() }
    }

    fn started() -> UiRuntime<Shout> {
        let mut ui = UiRuntime::default();
        ui.start();
        ui
    }

    #[test]
    fn a_field_gets_a_patch_only_if_the_app_changes_the_text() {
        let mut ui = started();

        let patches = send(&mut ui, FIELD, change("A"));
        assert!(!patches.iter().any(|p| matches!(p, Patch::Update { .. })));

        // The model stays "A", but the native field shows "a".
        let patches = send(&mut ui, FIELD, change("a"));
        assert!(matches!(
            &patches[..],
            [Patch::Update { id: FIELD, widget: Widget::TextField { value, .. }, .. }] if value == "A"
        ));
    }

    #[test]
    fn a_tab_the_app_refuses_is_selected_back() {
        let mut ui = started();
        assert_eq!(
            send(&mut ui, TABS, Action::Select { index: 1 }),
            [Patch::Update {
                id: TABS,
                widget: Widget::Tabs { selected: 0 },
                fill: false,
            }]
        );
    }

    #[test]
    fn a_switch_the_app_refuses_is_switched_back() {
        #[derive(Default)]
        struct Refuses;
        impl App for Refuses {
            type Event = bool;
            type Model = ();
            type ViewModel = Node<bool>;
            type Effect = UiEffect;
            fn update(&self, _: bool, (): &mut ()) -> Command<UiEffect, bool> {
                render()
            }
            fn view(&self, (): &()) -> Node<bool> {
                crate::Toggle::new("Wi-Fi", false, |on| on).into()
            }
        }
        let mut ui = UiRuntime::<Refuses>::default();
        ui.start();
        let event = UiEvent {
            node: 1,
            action: Action::Toggle { on: true },
        };
        let patches = ui.dispatch(event).unwrap().patches;
        assert!(matches!(
            &patches[..],
            [Patch::Update {
                widget: Widget::Toggle { on: false, .. },
                ..
            }]
        ));
    }

    #[test]
    fn a_choice_the_app_refuses_is_chosen_back() {
        #[derive(Default)]
        struct OnlyFirst;
        impl App for OnlyFirst {
            type Event = usize;
            type Model = ();
            type ViewModel = Node<usize>;
            type Effect = UiEffect;
            fn update(&self, _: usize, (): &mut ()) -> Command<UiEffect, usize> {
                render()
            }
            fn view(&self, (): &()) -> Node<usize> {
                crate::Select::new("Size", ["S", "L"], Some(0), |index| index).into()
            }
        }
        let mut ui = UiRuntime::<OnlyFirst>::default();
        ui.start();
        let select = |index| UiEvent {
            node: 1,
            action: Action::Select { index },
        };
        assert!(matches!(
            &ui.dispatch(select(1)).unwrap().patches[..],
            [Patch::Update {
                widget: Widget::Select {
                    selected: Some(0),
                    ..
                },
                ..
            }]
        ));
        assert!(matches!(
            ui.dispatch(select(2)),
            Err(UiError::UnsupportedAction(1))
        ));
    }

    /// Has one of each widget that is new to the user's choices, and keeps what it is told.
    #[derive(Default)]
    struct Choices;

    #[derive(Debug, Clone, PartialEq)]
    enum Choice {
        Extras(Vec<usize>),
        Typed(String),
        Town(usize),
        Starred(String),
    }

    impl App for Choices {
        type Event = Choice;
        type Model = Option<Choice>;
        type ViewModel = Node<Choice>;
        type Effect = UiEffect;
        fn update(&self, event: Choice, model: &mut Self::Model) -> Command<UiEffect, Choice> {
            *model = Some(event);
            render()
        }
        fn view(&self, model: &Self::Model) -> Node<Choice> {
            let starred = match model {
                Some(Choice::Starred(key)) => Some(key),
                _ => None,
            };
            let extras = match model {
                Some(Choice::Extras(extras)) => extras.clone(),
                // Not in order, twice, and one that there is not.
                _ => vec![2, 0, 2, 9],
            };
            Column::new()
                .child(MultiSelect::new(
                    "Extras",
                    ["A", "B", "C"],
                    extras,
                    Choice::Extras,
                ))
                .child(
                    TextField::new("Town", "P", Choice::Typed)
                        .error(starred)
                        .suggestions(["Paro", "Punakha"], Choice::Town),
                )
                .child(List::new(["x", "y"], |key| *key, Text::new).action(
                    "Star",
                    IconName::Star,
                    Choice::Starred,
                ))
                .into()
        }
    }

    #[test]
    fn choices_reach_the_app() {
        let mut ui = UiRuntime::<Choices>::default();
        ui.start();
        let mut send = |node, action| {
            ui.dispatch(UiEvent { node, action })?;
            Ok(ui.tree.find_mut(node).unwrap().widget.clone())
        };
        let selected = |widget| match widget {
            Ok(Widget::MultiSelect { selected, .. }) => selected,
            other => panic!("{other:?}"),
        };
        let select = |index| Action::Select { index };
        assert_eq!(selected(send(2, select(1))), [0, 1, 2]);
        assert_eq!(selected(send(2, select(0))), [1, 2]);
        assert_eq!(send(2, select(3)), Err(UiError::UnsupportedAction(2)));

        // The app doesn't change the text, so the field still shows it.
        assert!(matches!(
            send(3, select(1)),
            Ok(Widget::TextField { value, .. }) if value == "P"
        ));
        assert_eq!(send(3, select(2)), Err(UiError::UnsupportedAction(3)));

        let star = |row, index| Action::RowAction { row, index };
        assert_eq!(send(4, star(6, 1)), Err(UiError::UnsupportedAction(4)));
        assert_eq!(send(4, star(9, 0)), Err(UiError::UnknownNode(9)));
        let delete = Action::Delete { row: 6 };
        assert_eq!(send(4, delete), Err(UiError::UnsupportedAction(4)));
        send(4, star(6, 0)).unwrap();
        assert!(matches!(
            &ui.tree.find_mut(3).unwrap().widget,
            Widget::TextField { error: Some(key), .. } if key == "y"
        ));
    }

    #[test]
    fn a_disabled_button_can_not_be_pressed() {
        #[derive(Default)]
        struct Once;
        impl App for Once {
            type Event = ();
            type Model = u8;
            type ViewModel = Node<()>;
            type Effect = UiEffect;
            fn update(&self, (): (), presses: &mut u8) -> Command<UiEffect, ()> {
                *presses += 1;
                render()
            }
            fn view(&self, presses: &u8) -> Node<()> {
                Button::new("Send", ()).disabled(*presses > 0).into()
            }
        }
        let mut ui = UiRuntime::<Once>::default();
        ui.start();
        let press = || UiEvent {
            node: 1,
            action: Action::Press,
        };
        assert!(matches!(
            &ui.dispatch(press()).unwrap().patches[..],
            [Patch::Update {
                widget: Widget::Button { disabled: true, .. },
                ..
            }]
        ));
        assert!(matches!(
            ui.dispatch(press()),
            Err(UiError::UnsupportedAction(1))
        ));
    }

    #[test]
    fn deleting_a_row_sends_its_key() {
        let mut ui = started();
        send(&mut ui, FIELD, change("AB"));
        let row = ui.tree.find_mut(LIST).unwrap().children[0].id;

        send(&mut ui, LIST, Action::Delete { row });
        assert!(matches!(
            ui.core().view().children()[0].widget(),
            Widget::TextField { value, .. } if value == "B"
        ));
    }

    #[test]
    fn wrong_events_are_errors_and_change_nothing() {
        let mut ui = started();
        send(&mut ui, FIELD, change("A"));

        let unknown = UiEvent {
            node: 999,
            action: Action::Press,
        };
        assert_eq!(ui.dispatch(unknown).unwrap_err(), UiError::UnknownNode(999));
        let unsupported = UiEvent {
            node: BUTTON,
            action: change("x"),
        };
        assert_eq!(
            ui.dispatch(unsupported).unwrap_err(),
            UiError::UnsupportedAction(BUTTON)
        );
        assert_eq!(ui.refresh(), []);
    }
}
