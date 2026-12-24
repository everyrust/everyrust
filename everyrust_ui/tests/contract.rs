//! Holds the JSON that Rust writes to the fixtures that the Swift tests read.
//!
//! If you change the protocol on purpose, run this with `UPDATE_FIXTURES=1`, and
//! then update the renderer until its tests pass.

use everyrust_core::{App, Command, render::render};
use everyrust_ui::{Action, Patch, UiEvent, prelude::*};

#[derive(Default)]
struct Gallery;

#[derive(Default)]
struct Model {
    changed: bool,
}

#[derive(Clone)]
struct Change;

impl App for Gallery {
    type Event = Change;
    type Model = Model;
    type ViewModel = Node<Change>;
    type Effect = UiEffect;

    fn update(&self, _: Change, model: &mut Model) -> Command<UiEffect, Change> {
        model.changed = true;
        render()
    }

    /// Uses every widget, and changes in a way that uses every kind of patch.
    fn view(&self, model: &Model) -> Node<Change> {
        let rows = if model.changed {
            ["b", "c", "a", "new"]
        } else {
            ["a", "b", "c", "old"]
        };
        let list = List::new(
            rows,
            |r| *r,
            |r| {
                Row::new()
                    .child(Icon::new(IconName::Note, ""))
                    .child(Text::new(r).headline())
            },
        )
        .on_delete(|_| Change);
        let form = Column::new()
            .child(Text::new(if model.changed { "After" } else { "Before" }).title())
            .child(Text::new("Body"))
            .child(Text::new("Caption").caption())
            .child(TextField::new("Name", "Ünï \"quoted\"\n", |_| Change).multiline())
            .child(Button::new("Save", Change).primary().icon(IconName::Edit))
            .child(Button::new("Delete", Change).destructive())
            .child(Button::new("Open", Change).content(Text::new("Content")));
        Tabs::new(0, |_| Change)
            .tab(
                "List",
                IconName::List,
                Navigation::new(
                    Screen::new("Items", list)
                        .toolbar(Button::new("Add", Change).icon(IconName::Add)),
                    |_| Change,
                )
                .push("form", Screen::new("Form", form)),
            )
            .tab(
                "Icons",
                IconName::Settings,
                Row::new()
                    .child(Icon::new(IconName::Delete, "Bin"))
                    .child(Icon::new(IconName::Search, "Find")),
            )
            .into()
    }
}

fn check(name: &str, patches: &[Patch]) {
    let path = format!(
        "{}/../swift/EveryrustUI/Tests/EveryrustUITests/Fixtures/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let reply = serde_json::json!({ "patches": patches, "error": null });
    let actual = serde_json::to_string_pretty(&reply).unwrap() + "\n";
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), actual, "{name}");
}

#[test]
fn replies_match_the_fixtures() {
    let mut ui = UiRuntime::<Gallery>::default();
    check("start", &ui.start());
    // Node 1 is the tab bar.
    let event = UiEvent {
        node: 1,
        action: Action::Select { index: 0 },
    };
    check("change", &ui.dispatch(event).unwrap().patches);
}

#[test]
fn events_from_the_renderer_can_be_read() {
    let events: Vec<UiEvent> = serde_json::from_str(include_str!(
        "../../swift/EveryrustUI/Tests/EveryrustUITests/Fixtures/events.json"
    ))
    .unwrap();
    let actions: Vec<_> = events.into_iter().map(|e| e.action).collect();
    assert_eq!(
        actions,
        [
            Action::Press,
            Action::Change { text: "ü".into() },
            Action::Select { index: 2 },
            Action::Back { depth: 1 },
            Action::Delete { row: 9 },
        ]
    );
}
