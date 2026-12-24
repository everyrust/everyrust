//! Keeps values on the device, as JSON. It is not encrypted, so secrets belong in `security`
//! and not here.

use everyrust_core::Command;
use everyrust_ui::{prelude::*, storage::error::KeyValueError};
use serde::{Serialize, de::DeserializeOwned};

/// The log says more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    /// The device could not read or write.
    Failed,
    /// There is a value, but not one that the app understands. Saving would replace it.
    Unreadable,
}

impl From<KeyValueError> for StorageError {
    fn from(error: KeyValueError) -> Self {
        log::error!("the storage failed: {error}");
        Self::Failed
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        // The whole error can have a part of the value in it, which is private.
        log::error!(
            "a value is not what the app expects: {:?}",
            error.classify()
        );
        Self::Unreadable
    }
}

/// Loads a value, or `None` if there is none yet.
pub fn load<T, Event>(
    key: &'static str,
    done: impl FnOnce(Result<Option<T>, StorageError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: DeserializeOwned + 'static,
    Event: Send + 'static,
{
    Storage::get(key).then_send(|saved| {
        done(match saved {
            Ok(Some(bytes)) => serde_json::from_slice(&bytes).map(Some).map_err(Into::into),
            Ok(None) => Ok(None),
            Err(error) => Err(error.into()),
        })
    })
}

pub fn save<Event: Send + 'static>(
    key: &'static str,
    value: &impl Serialize,
    done: impl FnOnce(Result<(), StorageError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event> {
    match serde_json::to_vec(value) {
        Ok(json) => {
            Storage::set(key, json).then_send(|saved| done(saved.map(|_| ()).map_err(Into::into)))
        }
        Err(error) => Command::event(done(Err(error.into()))),
    }
}
