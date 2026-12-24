use everyrust_ui::{UiEffect, storage::KeyValueOperation};
use {{crate}}::{
    core::enums::Language,
    features::settings::{Event, State, update},
};

#[test]
fn saves_the_language_in_a_form_that_can_be_loaded() {
    let mut state = State::default();
    let mut command = update(Event::LanguageChosen(1), &mut state);

    assert_eq!(state.language(), Language::German);
    let save = command.effects().find_map(UiEffect::into_storage);
    let KeyValueOperation::Set { value, .. } = save.unwrap().operation else {
        panic!("the language is saved");
    };
    let loaded: Language = serde_json::from_slice(&value).unwrap();
    assert_eq!(loaded, Language::German);
}
