use everyrust_core::Command;
use everyrust_ui::UiEffect;

use super::{Event, Notes};
use crate::core::{constants::storage_keys, storage};

// If the notes were on a server, this would use `ApiClient`, and the other files could stay.

pub fn load() -> Command<UiEffect, Event> {
    storage::load(storage_keys::NOTES, |notes| {
        Event::Loaded(notes.map(Option::unwrap_or_default))
    })
}

pub fn save(notes: &Notes) -> Command<UiEffect, Event> {
    storage::save(storage_keys::NOTES, notes, Event::Saved)
}
