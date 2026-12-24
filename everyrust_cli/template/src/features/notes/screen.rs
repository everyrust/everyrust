use everyrust_ui::prelude::*;

use super::{Event, Note, State};
use crate::core::i18n::{self, Strings};

/// `AppEvent` is the event of the whole app, which this feature doesn't know.
pub fn screen<AppEvent>(state: &State, text: &Strings) -> Navigation<AppEvent>
where
    AppEvent: From<Event> + Clone + Send + Sync + 'static,
{
    let navigation = Navigation::new(list(state, text), |_| Event::Closed.into());
    match state.open() {
        Some(note) => navigation.push(note.id.to_string(), editor(note, state, text)),
        None => navigation,
    }
}

fn list<AppEvent>(state: &State, text: &Strings) -> Screen<AppEvent>
where
    AppEvent: From<Event> + Clone + Send + Sync + 'static,
{
    let mut content = Column::new();
    if state.failed {
        content = content.child(Text::new(text.storage_failed).caption());
    }
    let Some(notes) = state.notes() else {
        return Screen::new(text.notes.title, content);
    };
    let found = notes.search(&state.search);
    content = if notes.is_empty() {
        content.child(Text::new(text.notes.empty).caption())
    } else if found.is_empty() {
        content.child(Text::new(text.notes.nothing_found).caption())
    } else {
        content.child(
            List::new(
                found,
                |note| note.id.to_string(),
                |note| row(note, &text.notes),
            )
            // The key of a row is the id of its note.
            .on_delete(|key| Event::Deleted(key.parse().expect("the key is an id")).into()),
        )
    };
    Screen::new(text.notes.title, content)
        .search(text.notes.search, &state.search, |text| {
            Event::Searched(text).into()
        })
        .toolbar(
            Button::new(text.notes.add, Event::AddPressed.into())
                .icon(IconName::Add)
                .primary(),
        )
}

fn row<AppEvent: From<Event>>(note: &Note, text: &i18n::Notes) -> Button<AppEvent>
where
    AppEvent: Clone + Send + Sync + 'static,
{
    let title = title(note, text);
    let mut content = Column::new().child(Text::new(title).headline());
    if !note.body.is_empty() {
        content = content.child(Text::new(&note.body).caption());
    }
    Button::new(title, Event::Opened(note.id).into()).content(content)
}

fn editor<AppEvent>(note: &Note, state: &State, text: &Strings) -> Screen<AppEvent>
where
    AppEvent: From<Event> + 'static,
{
    let mut content = Column::new()
        .child(TextField::new(text.notes.note_title, &note.title, |text| {
            Event::TitleChanged(text).into()
        }))
        .child(
            TextField::new(text.notes.note_body, &note.body, |text| {
                Event::BodyChanged(text).into()
            })
            .multiline(),
        )
        .child(Text::new((text.notes.words)(note.words())).caption());
    if state.failed {
        content = content.child(Text::new(text.storage_failed).caption());
    }
    Screen::new(title(note, &text.notes), content)
}

fn title<'a>(note: &'a Note, text: &i18n::Notes) -> &'a str {
    if note.title.trim().is_empty() {
        text.untitled
    } else {
        &note.title
    }
}
