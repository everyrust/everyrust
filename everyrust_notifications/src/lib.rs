//! Reminders that the app plans, as notifications of the platform, as a plugin of Everyrust.
//!
//! The platform shows them also when the app is closed. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_notifications) says how to
//! add it to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_notifications::Reminder;
//!
//! enum Event {
//!     Planned(Result<(), PluginError>),
//! }
//!
//! let day = Date::new(2026, 12, 28).unwrap();
//! let nine = Time::new(9, 0).unwrap();
//! let reminder = Reminder::new("order-7", day, nine, "Your tea comes today")
//!     .text("2 × Butter tea")
//!     .link("teashop://orders");
//!
//! let mut command: Command<UiEffect, Event> =
//!     reminder.clone().request().then_send(Event::Planned);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(reminder));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Date, Time,
    plugin::{self, Call, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

/// Asks the user if the app may show notifications:
/// `AllowNotifications {}.request().then_send(Event::Allowed)`.
///
/// The answer is [`PluginError::Denied`] if the user does not want them. The platform shows the
/// question only once or twice, and then gives the same answer again. So ask when the user turns
/// on something that needs it, and not when the app starts.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowNotifications {}

impl AllowNotifications {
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

impl Call for AllowNotifications {
    const NAME: &'static str = "everyrust_notifications.allow";
    type Output = ();
}

/// A notification that the platform shows once, at a time that the app plans now:
/// `Reminder::new("order-7", day, time, "Your tea comes today").request().then_send(Event::Planned)`.
///
/// The answer is an error if the time is over, or if the user does not allow notifications. If
/// the user was not asked yet, this asks.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    id: String,
    day: Date,
    time: Time,
    title: String,
    text: String,
    link: Option<String>,
}

impl Reminder {
    /// The day and time are those of the place where the user is then.
    ///
    /// `id` is a name of your own, to [cancel](CancelReminder) it. A new reminder with the same
    /// `id` takes the place of the old one.
    pub fn new(id: impl Into<String>, day: Date, time: Time, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            day,
            time,
            title: title.into(),
            text: String::new(),
            link: None,
        }
    }

    /// More, below the title. Others can see it on the locked screen.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// What a tap opens, such as `teashop://orders`. The app gets it as the `link` event of
    /// `export_app!`, as if the user opened that link. Without one, a tap only opens the app.
    #[must_use]
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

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

impl Call for Reminder {
    const NAME: &'static str = "everyrust_notifications.remind";
    type Output = ();
}

/// Takes back the [`Reminder`] with this `id`, also if the user can see it already. It is no error
/// if there is none.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CancelReminder {
    id: String,
}

impl CancelReminder {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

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

impl Call for CancelReminder {
    const NAME: &'static str = "everyrust_notifications.cancel";
    type Output = ();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_read_these() {
        let day = Date::new(2026, 12, 28).unwrap();
        let reminder = Reminder::new("order-7", day, Time::new(9, 0).unwrap(), "Tea");
        assert_eq!(
            serde_json::to_string(&reminder).unwrap(),
            r#"{"id":"order-7","day":"2026-12-28","time":"09:00","title":"Tea","text":"","link":null}"#
        );
        let cancel = serde_json::to_string(&CancelReminder::new("order-7")).unwrap();
        assert_eq!(cancel, r#"{"id":"order-7"}"#);
    }
}
