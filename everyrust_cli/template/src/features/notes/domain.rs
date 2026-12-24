use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u32,
    pub title: String,
    pub body: String,
}

impl Note {
    pub fn words(&self) -> usize {
        self.body.split_whitespace().count()
    }

    fn has(&self, text: &str) -> bool {
        [&self.title, &self.body]
            .iter()
            .any(|part| part.to_lowercase().contains(text))
    }
}

/// All notes, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notes {
    notes: Vec<Note>,
    /// An id is never used again, also not after its note was deleted.
    next_id: u32,
}

impl Notes {
    /// Adds an empty note, and returns its id.
    pub fn add(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let note = Note {
            id,
            title: String::new(),
            body: String::new(),
        };
        self.notes.insert(0, note);
        id
    }

    pub fn get(&self, id: u32) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Note> {
        self.notes.iter_mut().find(|note| note.id == id)
    }

    pub fn delete(&mut self, id: u32) {
        self.notes.retain(|note| note.id != id);
    }

    pub const fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// The notes with this text, in any case. An empty text is in all of them.
    pub fn search(&self, text: &str) -> Vec<&Note> {
        let text = text.trim().to_lowercase();
        self.notes.iter().filter(|note| note.has(&text)).collect()
    }
}
