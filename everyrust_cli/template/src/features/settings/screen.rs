use everyrust_ui::prelude::*;

use super::{Event, State};
use crate::core::{enums::Language, i18n::Strings};

pub fn screen<AppEvent>(state: &State, text: &Strings) -> Screen<AppEvent>
where
    AppEvent: From<Event> + 'static,
{
    let selected = Language::ALL
        .iter()
        .position(|language| *language == state.language());
    let languages = Select::new(
        text.settings.language,
        Language::ALL.map(Language::name),
        selected,
        |index| Event::LanguageChosen(index).into(),
    )
    .error(state.failed.then_some(text.storage_failed));
    Screen::new(text.settings.title, Column::new().child(languages))
}
