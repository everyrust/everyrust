//! One folder for each feature. A feature uses `core`, but never another feature.
//!
//! - `domain.rs`: its rules, in plain Rust. It knows nothing of the other files
//! - `data.rs`: where its values come from, such as the storage or the API
//! - `state.rs`: what it knows, what can happen, and what then changes
//! - `screen.rs`: what the user sees
//!
//! If a file gets too long, make it a folder with the same name. A new feature also needs a
//! line here, its state and events in `app.rs`, and a file in the folder `tests`.

pub mod notes;
pub mod settings;
