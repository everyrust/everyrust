use everyrust_core::Command;
use everyrust_ui::{UiEffect, storage::KeyValueOperation};
use {{crate}}::{
    core::storage::StorageError,
    features::notes::{Event, Notes, State, update},
};

/// The feature after its notes were loaded.
fn loaded(notes: Notes) -> State {
    let mut state = State::default();
    let _ = update(Event::Loaded(Ok(notes)), &mut state);
    state
}

/// The notes that a command saves, or `None` if it saves nothing.
fn saved(mut command: Command<UiEffect, Event>) -> Option<Notes> {
    let request = command.effects().find_map(UiEffect::into_storage)?;
    match request.operation {
        KeyValueOperation::Set { key, value } if key == "notes" => {
            Some(serde_json::from_slice(&value).unwrap())
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn adds_a_note_opens_it_and_saves_each_change() {
    let mut state = loaded(Notes::default());
    let _ = update(Event::AddPressed, &mut state);
    let _ = update(Event::TitleChanged("Tea".into()), &mut state);
    let command = update(Event::BodyChanged("Buy more mint".into()), &mut state);

    let note = state.open().unwrap();
    assert_eq!((note.title.as_str(), note.words()), ("Tea", 3));
    assert_eq!(saved(command).as_ref(), state.notes());

    let _ = update(Event::Closed, &mut state);
    assert_eq!(state.open(), None);
}

#[test]
fn a_deleted_note_is_gone_and_its_id_is_not_used_again() {
    let mut notes = Notes::default();
    let id = notes.add();
    let mut state = loaded(notes);

    let command = update(Event::Deleted(id), &mut state);

    assert!(saved(command).unwrap().is_empty());
    let _ = update(Event::AddPressed, &mut state);
    assert_ne!(state.open().unwrap().id, id);
}

#[test]
fn notes_that_can_not_be_read_are_not_replaced() {
    let mut state = State::default();
    let _ = update(Event::Loaded(Err(StorageError::Unreadable)), &mut state);
    assert_eq!(saved(update(Event::AddPressed, &mut state)), None);
}

#[test]
fn searches_titles_and_texts_in_any_case() {
    let mut notes = Notes::default();
    for (title, body) in [("Tea", "mint"), ("Shopping", "green TEA"), ("Work", "")] {
        let id = notes.add();
        let note = notes.get_mut(id).unwrap();
        (note.title, note.body) = (title.into(), body.into());
    }
    let titles = |text| -> Vec<_> { notes.search(text).iter().map(|n| &n.title).collect() };
    assert_eq!(titles(" tea "), ["Shopping", "Tea"]);
    assert_eq!(titles("").len(), 3);
    assert!(titles("coffee").is_empty());
}
