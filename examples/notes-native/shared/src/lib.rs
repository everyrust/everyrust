//! A notes app with all of its UI in Rust.

use everyrust_core::{App, Command, render::render};
use everyrust_ui::prelude::*;

everyrust_ui::export_app!(Notes);

#[derive(Default)]
pub struct Notes;

#[derive(Clone, Debug)]
pub enum Event {
    TabSelected(usize),
    AddPressed,
    NoteOpened(u32),
    WentBack,
    TitleChanged(String),
    BodyChanged(String),
    NoteDeleted(String),
    FilterChanged(String),
}

pub struct Note {
    id: u32,
    title: String,
    body: String,
}

pub struct Model {
    tab: usize,
    notes: Vec<Note>,
    next_id: u32,
    open: Option<u32>,
    filter: String,
}

impl Default for Model {
    fn default() -> Self {
        let note = |id, title: &str, body: &str| Note {
            id,
            title: title.into(),
            body: body.into(),
        };
        Self {
            tab: 0,
            notes: vec![
                note(1, "Welcome", "This whole screen is written in Rust."),
                note(2, "Shopping", "Milk, eggs, bread"),
            ],
            next_id: 3,
            open: None,
            filter: String::new(),
        }
    }
}

impl Model {
    fn open_note(&mut self) -> Option<&mut Note> {
        let id = self.open?;
        self.notes.iter_mut().find(|note| note.id == id)
    }
}

/// How many rows the "10,000 rows" tab has, to try the framework with a long list.
const ROWS: u32 = 10_000;

impl App for Notes {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::TabSelected(tab) => model.tab = tab,
            Event::AddPressed => {
                let id = model.next_id;
                model.next_id += 1;
                model.notes.insert(
                    0,
                    Note {
                        id,
                        title: String::new(),
                        body: String::new(),
                    },
                );
                model.open = Some(id);
            }
            Event::NoteOpened(id) => model.open = Some(id),
            Event::WentBack => model.open = None,
            Event::TitleChanged(title) => {
                if let Some(note) = model.open_note() {
                    note.title = title;
                }
            }
            Event::BodyChanged(body) => {
                if let Some(note) = model.open_note() {
                    note.body = body;
                }
            }
            Event::NoteDeleted(id) => model.notes.retain(|note| note.id.to_string() != id),
            Event::FilterChanged(filter) => model.filter = filter,
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        Tabs::new(model.tab, Event::TabSelected)
            .tab("Notes", IconName::Note, notes(model))
            .tab("10,000 rows", IconName::List, long_list(model))
            .into()
    }
}

fn notes(model: &Model) -> Navigation<Event> {
    let list =
        List::new(&model.notes, |note| note.id.to_string(), row).on_delete(Event::NoteDeleted);
    let root = Screen::new("Notes", list).toolbar(
        Button::new("Add note", Event::AddPressed)
            .icon(IconName::Add)
            .primary(),
    );
    let navigation = Navigation::new(root, |_| Event::WentBack);

    match model.notes.iter().find(|note| Some(note.id) == model.open) {
        Some(note) => navigation.push(note.id.to_string(), editor(note)),
        None => navigation,
    }
}

fn title(note: &Note) -> &str {
    if note.title.is_empty() {
        "New note"
    } else {
        &note.title
    }
}

fn row(note: &Note) -> Button<Event> {
    let mut content = Column::new().child(Text::new(title(note)).headline());
    if !note.body.is_empty() {
        content = content.child(Text::new(&note.body).caption());
    }
    Button::new(title(note), Event::NoteOpened(note.id)).content(content)
}

fn editor(note: &Note) -> Screen<Event> {
    let words = note.body.split_whitespace().count();
    Screen::new(
        title(note),
        Column::new()
            .child(TextField::new("Title", &note.title, Event::TitleChanged))
            .child(TextField::new("Write something", &note.body, Event::BodyChanged).multiline())
            .child(Text::new(format!("{words} words")).caption())
            .child(Button::new("Done", Event::WentBack).primary()),
    )
}

fn long_list(model: &Model) -> Navigation<Event> {
    let rows = (1..=ROWS)
        .map(|n| n.to_string())
        .filter(|n| n.contains(&model.filter));
    Navigation::new(
        Screen::new(
            "10,000 rows",
            Column::new()
                .child(TextField::new(
                    "Filter by number",
                    &model.filter,
                    Event::FilterChanged,
                ))
                .child(List::new(rows, Clone::clone, |n| {
                    Text::new(format!("Row {n}"))
                })),
        ),
        |_| Event::WentBack,
    )
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use everyrust_ui::{Action, Patch, UiEvent, Widget};

    use super::*;

    /// The id of the first node that matches.
    fn find(nodes: &[Patch], matches: impl Fn(&Widget) -> bool + Copy) -> Option<u64> {
        fn search(
            node: &everyrust_ui::WireNode,
            matches: impl Fn(&Widget) -> bool + Copy,
        ) -> Option<u64> {
            if matches(&node.widget) {
                return Some(node.id);
            }
            node.children.iter().find_map(|c| search(c, matches))
        }
        nodes.iter().find_map(|patch| match patch {
            Patch::Root { node } | Patch::Insert { node, .. } => search(node, matches),
            _ => None,
        })
    }

    fn button(name: &'static str) -> impl Fn(&Widget) -> bool + Copy {
        move |w| matches!(w, Widget::Button { label, .. } if label == name)
    }

    #[test]
    fn add_type_and_go_back() {
        let mut ui = UiRuntime::<Notes>::default();
        let add = find(&ui.start(), button("Add note")).unwrap();
        let mut send = |node, action| ui.dispatch(UiEvent { node, action }).unwrap().patches;

        let editor = send(add, Action::Press);
        let field = find(&editor, |w| matches!(w, Widget::TextField { .. })).unwrap();
        let done = find(&editor, button("Done")).unwrap();

        // The field itself needs no patch, only the title and the row.
        let patches = send(field, Action::Change { text: "Hi".into() });
        assert!(
            patches
                .iter()
                .all(|p| !matches!(p, Patch::Update { id, .. } if *id == field))
        );
        assert!(patches.len() <= 3, "{patches:?}");

        let patches = send(done, Action::Press);
        assert!(matches!(patches[..], [Patch::Remove { .. }]));
    }

    /// Run with `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints timings"]
    fn timings() {
        let mut ui = UiRuntime::<Notes>::default();
        let time = |name,
                    ui: &mut UiRuntime<Notes>,
                    f: &mut dyn FnMut(&mut UiRuntime<Notes>) -> Vec<Patch>| {
            let start = Instant::now();
            let patches = f(ui);
            println!("{name}: {:?}, {} patches", start.elapsed(), patches.len());
            patches
        };
        let start = time("first screen", &mut ui, &mut UiRuntime::start);
        let filter = find(&start, |w| matches!(w, Widget::TextField { .. })).unwrap();
        let add = find(&start, button("Add note")).unwrap();
        for (name, node, action) in [
            ("open a note", add, Action::Press),
            ("filter to 1", filter, Action::Change { text: "1".into() }),
            (
                "clear filter",
                filter,
                Action::Change {
                    text: String::new(),
                },
            ),
        ] {
            time(name, &mut ui, &mut |ui| {
                ui.dispatch(UiEvent {
                    node,
                    action: action.clone(),
                })
                .unwrap()
                .patches
            });
        }
    }
}
