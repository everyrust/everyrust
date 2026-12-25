//! The version of the app, its device and languages, and haptics, as a plugin of Everyrust.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_device) says how to
//! add it to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for,
//! and [`Device::new`] makes an answer:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_device::{Device, Haptic, Platform, ReadDevice};
//!
//! enum Event {
//!     DeviceRead(Result<Device, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> = Haptic::Success.play();
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(Haptic::Success));
//!
//! let mut command: Command<UiEffect, Event> = ReadDevice {}.request().then_send(Event::DeviceRead);
//! assert!(command.effects().any(|effect| effect.is_plugin()));
//!
//! let mut device = Device::new(Platform::Ios);
//! device.languages = vec!["dz-BT".into(), "en-US".into()];
//! assert_eq!(device.language(), Some("dz"));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::{fmt, future::Future};

use everyrust_core::{Command, Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Asks for the version of the app, its device and languages:
/// `ReadDevice {}.request().then_send(Event::DeviceRead)`.
///
/// The user can change the languages while the app is in the background. Ask again when it comes
/// back if your app uses them.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadDevice {}

impl Call for ReadDevice {
    const NAME: &'static str = "everyrust_device.read";
    type Output = Device;

    #[cfg(target_arch = "wasm32")]
    async fn run(self) -> Result<Device, PluginError> {
        Ok(web::device())
    }
}

impl ReadDevice {
    /// Ask the platform for it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Device, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

/// Where the app runs. A field is `None` if the platform does not say it. A browser says only the
/// languages.
///
/// Use it for a page about the app or a message to your support. To choose a layout, use
/// [`Width`](everyrust_ui::Width) and not the model.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Device {
    pub platform: Platform,
    /// The version that people see in the store, such as `1.2.0`.
    pub app_version: Option<String>,
    /// The number of the build, such as `42`.
    pub app_build: Option<String>,
    /// The version of iOS, iPadOS or Android, such as `18.5` or `16`.
    pub system_version: Option<String>,
    /// The name that the maker uses, such as `iPhone17,1` or `Google Pixel 9`.
    pub model: Option<String>,
    /// The languages that the user reads, the best one first, such as `en-US`.
    pub languages: Vec<String>,
}

impl Device {
    /// For the tests of an app. In the app, it comes from [`ReadDevice`].
    #[must_use]
    pub const fn new(platform: Platform) -> Self {
        Self {
            platform,
            app_version: None,
            app_build: None,
            system_version: None,
            model: None,
            languages: Vec::new(),
        }
    }

    /// The first language of the user, without the country: `en` for `en-US`.
    ///
    /// If your app doesn't have that one, look at the others in [`languages`](Self::languages).
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.languages.first()?.split('-').next()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// An iPad too.
    Ios,
    Android,
    Web,
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ios => "iOS",
            Self::Android => "Android",
            Self::Web => "Web",
        })
    }
}

/// Something that the user feels in the hand, in the way of the platform:
/// `Haptic::Success.play()`.
///
/// Use it together with something that the user sees, and only for what matters. The controls of
/// the platforms, such as a switch or a date picker, already have their own.
///
/// Nothing happens if the device can't do it or the user has turned it off, so there is no answer.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Haptic {
    /// Something worked, such as an order that was sent.
    Success,
    /// Something did not work, such as a form where something is missing.
    Error,
    /// Another value of many was chosen.
    Selection,
    /// The user did something with a view of your own, such as putting a card in its place.
    Tap,
}

impl Call for Haptic {
    const NAME: &'static str = "everyrust_device.haptic";
    type Output = ();

    #[cfg(target_arch = "wasm32")]
    async fn run(self) -> Result<(), PluginError> {
        web::play(self)
    }
}

impl Haptic {
    /// Ask the platform to do it. Put it next to what else happens:
    /// `render().and(Haptic::Success.play())`.
    pub fn play<Effect, Event>(self) -> Command<Effect, Event>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self).build()
    }
}
