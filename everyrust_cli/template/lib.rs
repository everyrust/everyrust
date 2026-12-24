//! The whole app: what it knows, what can happen, and what it shows.

use everyrust_core::{App, Command, render::render};
use everyrust_ui::{prelude::*, storage::DataResult};

everyrust_ui::export_app!(Counter, Event::Started);

#[derive(Default)]
pub struct Counter;

/// What the app knows.
#[derive(Default)]
pub struct Model {
    /// `None` until it is loaded.
    count: Option<u32>,
    problem: Option<String>,
}

/// What can happen.
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    Loaded(DataResult),
    Saved(DataResult),
    AddPressed,
    ResetPressed,
}

impl App for Counter {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    /// Changes the model after an event, and asks for work such as saving.
    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => return Storage::get("count").then_send(Event::Loaded),
            Event::Loaded(Ok(saved)) => {
                let saved = saved.and_then(|bytes| String::from_utf8(bytes).ok());
                model.count = Some(saved.and_then(|text| text.parse().ok()).unwrap_or(0));
            }
            Event::Loaded(Err(error)) | Event::Saved(Err(error)) => {
                model.problem = Some(error.to_string());
            }
            Event::Saved(Ok(_)) => model.problem = None,
            Event::AddPressed => return set_count(model, |count| count.saturating_add(1)),
            Event::ResetPressed => return set_count(model, |_| 0),
        }
        render()
    }

    /// Describes the screen. Everyrust draws it with the platform's own components.
    fn view(&self, model: &Model) -> Node<Event> {
        let mut content = Column::new();
        if let Some(count) = model.count {
            content = content
                .child(
                    Row::new()
                        .child(Text::new(format!("Count: {count}")).title().fill())
                        .child(Button::new("Add", Event::AddPressed).primary()),
                )
                .child(Button::new("Reset", Event::ResetPressed).destructive());
        }
        if let Some(problem) = &model.problem {
            content = content.child(Text::new(problem).caption());
        }
        Screen::new("{{display}}", content).into()
    }
}

fn set_count(model: &mut Model, change: impl Fn(u32) -> u32) -> Command<UiEffect, Event> {
    // Nothing to change before the saved count is loaded.
    let Some(count) = &mut model.count else {
        return Command::done();
    };
    *count = change(*count);
    render().and(Storage::set("count", count.to_string().into_bytes()).then_send(Event::Saved))
}

#[cfg(test)]
mod tests {
    use everyrust_ui::storage::KeyValueOperation;

    use super::*;

    #[test]
    fn add_counts_from_the_saved_number_and_saves() {
        let mut model = Model::default();
        let _ = Counter.update(Event::Loaded(Ok(Some(b"41".to_vec()))), &mut model);

        let mut command = Counter.update(Event::AddPressed, &mut model);

        assert_eq!(model.count, Some(42));
        let save = command.effects().find_map(UiEffect::into_storage);
        assert_eq!(
            save.expect("the count is saved").operation,
            KeyValueOperation::Set {
                key: "count".into(),
                value: b"42".to_vec()
            }
        );
    }
}
