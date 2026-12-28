//! Work that the app does while it is not on screen, such as sending what waits in the outbox of
//! `everyrust_sync`, as a plugin of Everyrust.
//!
//! The app gives the work a name and asks the platform to plan it with [`ScheduleTask`]. When the
//! system gives the app time, it starts the app without a window if it has to, and the app gets
//! the `background` event of `export_app!` with `BackgroundTime::Started` and that name. The app
//! does the work, and then says [`FinishTask`]. If the time is over first, the app gets
//! `BackgroundTime::Ended`. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_background) says how to add
//! it to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use std::time::Duration;
//!
//! use everyrust_background::ScheduleTask;
//!
//! enum Event {
//!     Scheduled(Result<(), PluginError>),
//! }
//!
//! let refresh = ScheduleTask::every("refresh", Duration::from_secs(60 * 60)).needs_network();
//! let mut command: Command<UiEffect, Event> =
//!     refresh.clone().request().then_send(Event::Scheduled);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(refresh));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

use std::{future::Future, time::Duration};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Asks the platform to give the app time for the work with this name:
/// `ScheduleTask::every("refresh", hour).needs_network().request().then_send(Event::Scheduled)`.
///
/// The system decides when. It is never earlier than asked, and often much later: iOS learns when
/// the user opens the app, and Android waits for a good moment for the battery. Don't use it for
/// something that has to happen at a time, such as a reminder.
///
/// A name is the same work. Asking again replaces what was planned for it, so it is fine to ask at
/// each start of the app. Use letters, digits, `-` and `_` in the name. iOS needs each name in the
/// `Info.plist` of the app, which the README shows.
///
/// The answer is [`PluginError::Unavailable`] if the platform can't do it: in a browser, on the iOS
/// simulator, if the user turned off "Background App Refresh", and if the name is not in the
/// `Info.plist`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScheduleTask {
    name: String,
    /// The shortest time from now, and between two runs.
    seconds: u64,
    repeats: bool,
    network: bool,
    charging: bool,
}

impl ScheduleTask {
    /// Again and again, at most once in each `interval`, and not before `interval` from now.
    /// Android waits at least 15 minutes.
    #[must_use]
    pub fn every(name: impl Into<String>, interval: Duration) -> Self {
        Self {
            name: name.into(),
            seconds: interval.as_secs(),
            repeats: true,
            network: false,
            charging: false,
        }
    }

    /// Once, not before `after` from now. If it failed, Android tries again later, and iOS does
    /// not.
    #[must_use]
    pub fn once(name: impl Into<String>, after: Duration) -> Self {
        Self {
            repeats: false,
            ..Self::every(name, after)
        }
    }

    /// Only with a network. On iOS, this matters only together with
    /// [`needs_charging`](Self::needs_charging), because a short refresh of the app has no such
    /// condition there.
    #[must_use]
    pub const fn needs_network(mut self) -> Self {
        self.network = true;
        self
    }

    /// Only while the device is charging. This is for long work, such as cleaning up a database.
    /// On iOS, it then has several minutes instead of about 30 seconds, but runs mostly at night.
    #[must_use]
    pub const fn needs_charging(mut self) -> Self {
        self.charging = true;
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

/// A browser can run work in the background only in a service worker, and the app's Rust code
/// runs in the page. So the answer there is [`PluginError::Unavailable`].
impl Call for ScheduleTask {
    const NAME: &'static str = "everyrust_background.schedule";
    type Output = ();
}

/// The work with this name is no longer planned: `CancelTask::new("refresh").request()`. If it is
/// running now, it still ends as usual.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CancelTask {
    name: String,
}

impl CancelTask {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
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

impl Call for CancelTask {
    const NAME: &'static str = "everyrust_background.cancel";
    type Output = ();

    /// Nothing is planned in a browser, so there is nothing to cancel.
    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<(), PluginError>> {
        std::future::ready(Ok(()))
    }
}

/// The app is done with the work that the `background` event asked for:
/// `FinishTask::new(name).request()`.
///
/// Say it as soon as the work is done, also if it failed, because the system gives the app less
/// time the next time if it waits for nothing. After this, the platform can stop the app at any
/// moment.
///
/// The time is short: about 30 seconds on iOS, and 10 minutes on Android. When it is over, the app
/// gets `BackgroundTime::Ended`, and the platform ends the work as failed and stops the app soon
/// after. A `FinishTask` after that does nothing. So keep the work safe to stop at any point and to
/// do again, as the outbox of `everyrust_sync` is.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct FinishTask {
    name: String,
    success: bool,
}

impl FinishTask {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            success: true,
        }
    }

    /// The work did not succeed. On Android, work that is planned [`once`](ScheduleTask::once) is
    /// then tried again later, with the backoff of `WorkManager`, and work that repeats waits for
    /// its next interval. iOS does not try again, and can give the app less time.
    #[must_use]
    pub const fn failed(mut self) -> Self {
        self.success = false;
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

impl Call for FinishTask {
    const NAME: &'static str = "everyrust_background.finish";
    type Output = ();

    /// Nothing runs in the background in a browser, so there is nothing to finish.
    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<(), PluginError>> {
        std::future::ready(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift and Kotlin read these names.
    #[test]
    fn the_fields_have_the_names_of_swift_and_kotlin() {
        fn json(value: &impl Serialize) -> String {
            serde_json::to_string(value).unwrap()
        }
        let hour = Duration::from_secs(3600);
        assert_eq!(
            json(&ScheduleTask::every("refresh", hour).needs_network()),
            r#"{"name":"refresh","seconds":3600,"repeats":true,"network":true,"charging":false}"#
        );
        assert_eq!(
            json(&ScheduleTask::once("clean", Duration::from_millis(1500)).needs_charging()),
            r#"{"name":"clean","seconds":1,"repeats":false,"network":false,"charging":true}"#
        );
        assert_eq!(json(&CancelTask::new("refresh")), r#"{"name":"refresh"}"#);
        assert_eq!(
            json(&FinishTask::new("refresh").failed()),
            r#"{"name":"refresh","success":false}"#
        );
    }
}
