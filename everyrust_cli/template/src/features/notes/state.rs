use everyrust_core::{Command, render::render};
use everyrust_ui::UiEffect;

use super::{Note, Notes, data};
use crate::core::storage::StorageError;

#[derive(Default)]
pub struct State {
    /// `None` until they are loaded. They can't be changed before that, so notes that could
    /// not be read are never replaced.
    notes: Option<Notes>,
    open: Option<u32>,
    pub(super) search: String,
    pub(super) failed: bool,
}

impl State {
    pub const fn notes(&self) -> Option<&Notes> {
        self.notes.as_ref()
    }

    /// The note that the user is looking at.
    pub fn open(&self) -> Option<&Note> {
        self.notes.as_ref()?.get(self.open?)
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Loaded(Result<Notes, StorageError>),
    Saved(Result<(), StorageError>),
    Searched(String),
    AddPressed,
    Opened(u32),
    Closed,
    TitleChanged(String),
    BodyChanged(String),
    Deleted(u32),
}

/// The work to do when the app starts.
pub fn start() -> Command<UiEffect, Event> {
    data::load()
}

/// Changes the state after an event, and asks for work such as saving.
pub fn update(event: Event, state: &mut State) -> Command<UiEffect, Event> {
    match event {
        Event::Loaded(Ok(notes)) => state.notes = Some(notes),
        Event::Loaded(Err(_)) => state.failed = true,
        Event::Saved(result) => state.failed = result.is_err(),
        Event::Searched(text) => state.search = text,
        Event::Opened(id) => state.open = Some(id),
        Event::Closed => state.open = None,
        Event::AddPressed => {
            if let Some(notes) = &mut state.notes {
                state.open = Some(notes.add());
                // Otherwise the new note could be hidden after the user goes back.
                state.search.clear();
            }
            return save(state);
        }
        Event::TitleChanged(title) => return change(state, |note| note.title = title),
        Event::BodyChanged(body) => return change(state, |note| note.body = body),
        Event::Deleted(id) => {
            if let Some(notes) = &mut state.notes {
                notes.delete(id);
            }
            return save(state);
        }
    }
    render()
}

/// Changes the open note.
fn change(state: &mut State, change: impl FnOnce(&mut Note)) -> Command<UiEffect, Event> {
    let open = state.open;
    let note = state.notes.as_mut().zip(open);
    if let Some(note) = note.and_then(|(notes, id)| notes.get_mut(id)) {
        change(note);
    }
    save(state)
}

fn save(state: &State) -> Command<UiEffect, Event> {
    match &state.notes {
        Some(notes) => render().and(data::save(notes)),
        None => Command::done(),
    }
}
