//! Asks who holds the device, with a face, a finger or the screen lock, as a plugin of Everyrust.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_unlock) says how to add
//! it to an app, and what it protects. In tests of your app, [`PluginOperation::read`] gives you
//! what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_unlock::Unlock;
//!
//! enum Event {
//!     Unlocked(Result<bool, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     Unlock::new("Show your orders").request().then_send(Event::Unlocked);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(Unlock::new("Show your orders")));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Asks for the face, the finger or the screen lock of the user:
/// `Unlock::new("Show your orders").request().then_send(Event::Unlocked)`.
///
/// The answer is `true` if it is the user, and `false` if they closed the screen or were not
/// recognised. It is [`PluginError::Unavailable`] if the device has no screen lock.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Unlock {
    reason: String,
}

impl Unlock {
    /// `reason` says what the user gets, such as "Show your orders". A browser does not show it.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<bool, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for Unlock {
    const NAME: &'static str = "everyrust_unlock.unlock";
    type Output = bool;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<bool, PluginError>> {
        web::unlock()
    }
}

/// Asks how the user unlocks this device, and shows nothing:
/// `ReadLock {}.request().then_send(Event::LockRead)`.
///
/// It is [`PluginError::Unavailable`] if there is no screen lock. Then don't offer to lock
/// anything.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLock {}

impl ReadLock {
    /// Ask the platform for it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Lock, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for ReadLock {
    const NAME: &'static str = "everyrust_unlock.read";
    type Output = Lock;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Lock, PluginError>> {
        web::lock()
    }
}

/// How the user unlocks the device, for the words on a button or a switch. If the face or the
/// finger does not work, the platform asks for the passcode itself.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Lock {
    /// Apple wants the name "Face ID" in the text.
    FaceId,
    /// Apple wants the name "Touch ID" in the text.
    TouchId,
    /// Something else, such as a passcode. Android and browsers don't say if it is a face or a
    /// finger, so it is always this there.
    ScreenLock,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_write_these() {
        let json = serde_json::to_string(&[Lock::FaceId, Lock::TouchId, Lock::ScreenLock]);
        assert_eq!(json.unwrap(), r#"["FaceId","TouchId","ScreenLock"]"#);
        let json = serde_json::to_string(&Unlock::new("Show your orders"));
        assert_eq!(json.unwrap(), r#"{"reason":"Show your orders"}"#);
    }
}
