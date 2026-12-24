use everyrust_core::{Command, render::render};
use everyrust_ui::UiEffect;

use super::data;
use crate::core::{enums::Language, storage::StorageError};

#[derive(Default)]
pub struct State {
    language: Language,
    pub(super) failed: bool,
}

impl State {
    pub const fn language(&self) -> Language {
        self.language
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Loaded(Result<Language, StorageError>),
    Saved(Result<(), StorageError>),
    /// The index in [`Language::ALL`].
    LanguageChosen(usize),
}

pub fn start() -> Command<UiEffect, Event> {
    data::load()
}

pub fn update(event: Event, state: &mut State) -> Command<UiEffect, Event> {
    match event {
        Event::Loaded(Ok(language)) => state.language = language,
        Event::Loaded(Err(_)) => state.failed = true,
        Event::Saved(result) => state.failed = result.is_err(),
        Event::LanguageChosen(index) => {
            let Some(language) = Language::ALL.get(index) else {
                return Command::done();
            };
            state.language = *language;
            return render().and(data::save(*language));
        }
    }
    render()
}
