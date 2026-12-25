//! Push notifications, which come from a server, as a plugin of Everyrust.
//!
//! The app asks for its [`PushAddress`] and gives it to your server, which sends to it with the
//! service of Apple or Google. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_push) says how to set these
//! up, and what to send. In tests of your app, [`PluginOperation::read`] gives you what it asked
//! for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_push::{PushAddress, StartPush};
//!
//! enum Event {
//!     PushStarted(Result<PushAddress, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     StartPush {}.request().then_send(Event::PushStarted);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(StartPush {}));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Lets your server send notifications to this device:
/// `StartPush {}.request().then_send(Event::PushStarted)`.
///
/// It asks the user if the app may show notifications, if nobody has asked yet. So the first time
/// should be when the user turns on something that needs it. After that, do it at each start of
/// the app, and give the address to your server if it is a new one: it can change at any time.
///
/// Without a network, the answer can come only when there is one again.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartPush {}

impl StartPush {
    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<PushAddress, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for StartPush {
    const NAME: &'static str = "everyrust_push.start";
    type Output = PushAddress;
}

/// The device no longer gets notifications from your server, for example because the user signed
/// out. The old address does not work any more, so tell your server to forget it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopPush {}

impl StopPush {
    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for StopPush {
    const NAME: &'static str = "everyrust_push.stop";
    type Output = ();
}

/// Where your server sends the notifications for this app on this device. As JSON, it is
/// `{"service":"apple","token":"…","sandbox":false}` or `{"service":"firebase","id":"…"}`.
///
/// Send it only over `https`, and don't show it to others.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "service", rename_all = "lowercase")]
pub enum PushAddress {
    /// The Apple Push Notification service, for iOS.
    Apple {
        /// The device token, in hexadecimal.
        token: String,
        /// Whether to send to `api.sandbox.push.apple.com`. It is so for an app that Xcode put on
        /// the device, and not for one from the App Store or `TestFlight`.
        sandbox: bool,
    },
    /// Firebase Cloud Messaging, for Android.
    Firebase {
        /// The Firebase installation id, for the field `fid` of a message.
        id: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_write_these() {
        let read = |json| serde_json::from_str::<PushAddress>(json).unwrap();
        assert_eq!(
            read(r#"{"service":"apple","token":"0aff","sandbox":true}"#),
            PushAddress::Apple {
                token: "0aff".into(),
                sandbox: true
            }
        );
        assert_eq!(
            read(r#"{"service":"firebase","id":"cX1"}"#),
            PushAddress::Firebase { id: "cX1".into() }
        );
    }
}
