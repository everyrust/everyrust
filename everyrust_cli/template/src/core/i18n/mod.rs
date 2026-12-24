//! The texts of the app, with a part for each feature. A text that a language lacks is an
//! error of the compiler.
//!
//! For a new language, add it to `core/enums/language.rs`, and a file for it here.

mod de;
mod en;

use super::enums::Language;

pub struct Strings {
    pub notes: Notes,
    pub settings: Settings,
    pub storage_failed: &'static str,
}

pub struct Notes {
    pub title: &'static str,
    pub add: &'static str,
    pub search: &'static str,
    pub empty: &'static str,
    pub nothing_found: &'static str,
    pub untitled: &'static str,
    pub note_title: &'static str,
    pub note_body: &'static str,
    pub words: fn(usize) -> String,
}

pub struct Settings {
    pub title: &'static str,
    pub language: &'static str,
}

pub const fn strings(language: Language) -> &'static Strings {
    match language {
        Language::English => &en::STRINGS,
        Language::German => &de::STRINGS,
    }
}
