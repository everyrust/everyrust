use everyrust_core::{
    App, Core, Request, ResolveError, capability::Operation, macros::effect,
    render::RenderOperation,
};
use everyrust_http::protocol::HttpRequest;
use everyrust_kv::KeyValueOperation;
use serde::Deserialize;
use thiserror::Error;

use crate::diff::{NodeId, Patch, Tree};
use crate::node::{Handler, Node, Widget};

/// What an app can ask for: a UI update, an HTTP request, or stored data.
#[effect]
#[derive(Debug)]
pub enum UiEffect {
    Render(RenderOperation),
    Http(HttpRequest),
    Storage(KeyValueOperation),
}

/// Something the user did, reported by the renderer.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct UiEvent {
    pub node: NodeId,
    pub action: Action,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    /// A button was pressed.
    Press,
    /// The text of a field is now `text`.
    Change { text: String },
    /// The tab at `index` was chosen.
    Select { index: usize },
    /// The user went back, and `depth` screens above the root are left.
    Back { depth: usize },
    /// The user deleted the row with the id `row`.
    Delete { row: NodeId },
    /// The switch is now on or off.
    Toggle { on: bool },
    /// The user wants to close a sheet or an alert.
    Close,
    /// The window is now this wide. The renderer sends it to the root node, and
    /// [`Host`](crate::Host) handles it.
    Resize { width: u32 },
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
    pub fn dispatch(&mut self, event: UiEvent) -> Result<Update<A::Effect>, UiError> {
        let UiEvent { node: id, action } = event;
        let node = self.tree.find_mut(id).ok_or(UiError::UnknownNode(id))?;

        let event = match (&node.handler, action) {
            (Some(Handler::Press(event)), Action::Press) => event(),
            (Some(Handler::Change(event)), Action::Change { text }) => {
                // The native field already shows this text. Record that, so that
                // an app that keeps another value gets a patch to correct it.
                if let Widget::TextField { value, .. } = &mut node.widget {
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
            (Some(Handler::Toggle(event)), Action::Toggle { on }) => {
                if let Widget::Toggle { on: shown, .. } | Widget::Checkbox { on: shown, .. } =
                    &mut node.widget
                {
                    *shown = on;
                }
                event(on)
            }
            (Some(Handler::Close(event)), Action::Close) => event(),
            (Some(Handler::Back(event)), Action::Back { depth }) => event(depth),
            (Some(Handler::Delete(event)), Action::Delete { row }) => {
                let key = node
                    .children
                    .iter()
                    .find(|child| child.id == row)
                    .and_then(|child| child.key.clone())
                    .ok_or(UiError::UnknownNode(row))?;
                event(key)
            }
            _ => return Err(UiError::UnsupportedAction(id)),
        };

        Ok(self.send(event))
    }
}

#[cfg(test)]
mod tests {
    use everyrust_core::{Command, render::render};

    use super::*;
    use crate::{Button, Column, IconName, List, Tabs, Text, TextField};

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
                    List::new(model.chars(), char::to_string, |c| Text::new(c))
                        .on_delete(Event::Delete),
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
