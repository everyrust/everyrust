//! Keeps secrets on the device, such as the token of a signed-in user.

mod secure_storage;

pub use secure_storage::{SecurityError, load, remove, save};
