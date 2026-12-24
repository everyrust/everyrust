//! What the user can choose for the whole app. It has no rules of its own, and so no
//! `domain.rs`.

mod data;
mod screen;
mod state;

pub use screen::screen;
pub use state::{Event, State, start, update};
