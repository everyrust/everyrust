use everyrust_core::Command;
use everyrust_ui::UiEffect;

use super::Event;
use crate::core::{constants::storage_keys, enums::Language, storage};

pub fn load() -> Command<UiEffect, Event> {
    storage::load(storage_keys::LANGUAGE, |language| {
        Event::Loaded(language.map(Option::unwrap_or_default))
    })
}

pub fn save(language: Language) -> Command<UiEffect, Event> {
    storage::save(storage_keys::LANGUAGE, &language, Event::Saved)
}
