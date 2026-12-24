use std::{fmt, future::Future};

use everyrust_core::{Command, Request, capability::Operation, command::RequestBuilder};
use thiserror::Error;

/// Keeps small secrets on the device, such as the token of a signed-in user:
/// `SecureStorage::set("token", bytes).then_send(Event::Saved)`.
///
/// On iOS they are in the Keychain. On Android they are encrypted with a key that the Keystore
/// keeps. They never leave the device, not even in a backup, and are gone after the user
/// removes the app and installs it again.
///
/// A browser has no such place, so there every result is
/// [`SecureStorageError::Unavailable`]. Keep the token in the model then, or let the server
/// use a cookie.
///
/// A value can be lost, such as when the user restores a phone. So keep only what the user or
/// the server can give again.
#[derive(Debug, Clone, Copy)]
pub struct SecureStorage;

impl SecureStorage {
    /// The value, or `None` if there is none.
    #[must_use]
    pub fn get<Effect, Event>(
        key: impl Into<String>,
    ) -> RequestBuilder<
        Effect,
        Event,
        impl Future<Output = Result<Option<Vec<u8>>, SecureStorageError>>,
    >
    where
        Effect: Send + From<Request<SecureStorageOperation>> + 'static,
        Event: Send + 'static,
    {
        Command::request_from_shell(SecureStorageOperation::Get { key: key.into() })
    }

    /// Keeps the value in place of the last one.
    #[must_use]
    pub fn set<Effect, Event>(
        key: impl Into<String>,
        value: Vec<u8>,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), SecureStorageError>>>
    where
        Effect: Send + From<Request<SecureStorageOperation>> + 'static,
        Event: Send + 'static,
    {
        let key = key.into();
        Command::request_from_shell(SecureStorageOperation::Set { key, value })
            .map(|result| result.map(drop))
    }

    /// Removes the value. It is not an error if there is none.
    #[must_use]
    pub fn delete<Effect, Event>(
        key: impl Into<String>,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), SecureStorageError>>>
    where
        Effect: Send + From<Request<SecureStorageOperation>> + 'static,
        Event: Send + 'static,
    {
        Command::request_from_shell(SecureStorageOperation::Delete { key: key.into() })
            .map(|result| result.map(drop))
    }
}

/// The request that [`SecureStorage`] makes. The answer is the value for `Get`, and otherwise
/// `None`.
#[derive(Clone, PartialEq, Eq)]
pub enum SecureStorageOperation {
    Get { key: String },
    Set { key: String, value: Vec<u8> },
    Delete { key: String },
}

/// Without the value, so that it never gets into a log.
impl fmt::Debug for SecureStorageOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, key) = match self {
            Self::Get { key } => ("Get", key),
            Self::Set { key, .. } => ("Set", key),
            Self::Delete { key } => ("Delete", key),
        };
        f.debug_struct(name)
            .field("key", key)
            .finish_non_exhaustive()
    }
}

impl Operation for SecureStorageOperation {
    type Output = Result<Option<Vec<u8>>, SecureStorageError>;
}

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum SecureStorageError {
    /// This platform has no safe place for secrets, such as a browser.
    #[error("this platform has no secure storage")]
    Unavailable,
    /// The value could not be read or written. The text is for developers.
    #[error("the secure storage failed: {0}")]
    Failed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_not_in_the_debug_text() {
        let operation = SecureStorageOperation::Set {
            key: "token".into(),
            value: vec![42],
        };
        assert_eq!(format!("{operation:?}"), r#"Set { key: "token", .. }"#);
    }
}
