use super::{Notes, Settings, Strings};

pub const STRINGS: Strings = Strings {
    notes: Notes {
        title: "Notes",
        add: "Add note",
        search: "Search",
        empty: "You have no notes yet.",
        nothing_found: "No note has this text.",
        untitled: "New note",
        note_title: "Title",
        note_body: "Write something",
        words: |count| match count {
            1 => "1 word".to_owned(),
            _ => format!("{count} words"),
        },
    },
    settings: Settings {
        title: "Settings",
        language: "Language",
    },
    storage_failed: "This could not be loaded or saved.",
};
