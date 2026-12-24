use super::{Notes, Settings, Strings};

pub const STRINGS: Strings = Strings {
    notes: Notes {
        title: "Notizen",
        add: "Notiz hinzufügen",
        search: "Suchen",
        empty: "Du hast noch keine Notizen.",
        nothing_found: "Keine Notiz enthält diesen Text.",
        untitled: "Neue Notiz",
        note_title: "Titel",
        note_body: "Schreib etwas",
        words: |count| match count {
            1 => "1 Wort".to_owned(),
            _ => format!("{count} Wörter"),
        },
    },
    settings: Settings {
        title: "Einstellungen",
        language: "Sprache",
    },
    storage_failed: "Das konnte nicht geladen oder gespeichert werden.",
};
