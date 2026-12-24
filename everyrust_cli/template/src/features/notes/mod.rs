//! An example of a feature: notes that the user can add, change, search and delete. The
//! README says how to remove it.

mod data;
mod domain;
mod screen;
mod state;

pub use domain::{Note, Notes};
pub use screen::screen;
pub use state::{Event, State, start, update};
