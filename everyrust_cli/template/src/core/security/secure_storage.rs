//! Secrets as JSON, in the Keychain of iOS or encrypted with the Keystore of Android.
//!
//! ```ignore
//! // In `data.rs`. TokenLoaded(Result<Option<String>, SecurityError>)
//! security::load("token", Event::TokenLoaded)
//! security::save("token", &token, Event::TokenSaved)
//! security::remove("token", Event::TokenRemoved)
//! ```

use everyrust_core::Command;
use everyrust_ui::{SecureStorageError, prelude::*};
use serde::{Serialize, de::DeserializeOwned};

/// The log says more, but never the secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityError {
    /// A browser can't keep secrets. Keep them in the model, so that the user signs in again
    /// after a reload, or let the server use a cookie.
    Unavailable,
    /// The device could not read or write. If it goes on, let the user sign in again.
    Failed,
    /// There is a secret, but not one that the app understands.
    Unreadable,
}

impl From<SecureStorageError> for SecurityError {
    fn from(error: SecureStorageError) -> Self {
        match error {
            SecureStorageError::Unavailable => Self::Unavailable,
            SecureStorageError::Failed(_) => {
                log::error!("{error}");
                Self::Failed
            }
        }
    }
}

impl From<serde_json::Error> for SecurityError {
    fn from(error: serde_json::Error) -> Self {
        // The whole error can have a part of the secret in it.
        log::error!(
            "a secret is not what the app expects: {:?}",
            error.classify()
        );
        Self::Unreadable
    }
}

/// Loads a secret, or `None` if there is none.
pub fn load<T, Event>(
    key: &'static str,
    done: impl FnOnce(Result<Option<T>, SecurityError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: DeserializeOwned + 'static,
    Event: Send + 'static,
{
    SecureStorage::get(key).then_send(|secret| {
        done(match secret {
            Ok(Some(bytes)) => serde_json::from_slice(&bytes).map(Some).map_err(Into::into),
            Ok(None) => Ok(None),
            Err(error) => Err(error.into()),
        })
    })
}

/// Keeps a secret in place of the last one.
pub fn save<Event: Send + 'static>(
    key: &'static str,
    secret: &impl Serialize,
    done: impl FnOnce(Result<(), SecurityError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event> {
    match serde_json::to_vec(secret) {
        Ok(json) => {
            SecureStorage::set(key, json).then_send(|saved| done(saved.map_err(Into::into)))
        }
        Err(error) => Command::event(done(Err(error.into()))),
    }
}

/// Removes a secret, such as when the user signs out.
pub fn remove<Event: Send + 'static>(
    key: &'static str,
    done: impl FnOnce(Result<(), SecurityError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event> {
    SecureStorage::delete(key).then_send(|removed| done(removed.map_err(Into::into)))
}
