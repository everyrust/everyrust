//! Share, copy, paste and open links, as a plugin of Everyrust.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_share) says how to
//! add it to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_share::{CopyText, Share};
//!
//! enum Event {
//!     Copied(Result<(), PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> = CopyText::new("4711").request().then_send(Event::Copied);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(CopyText::new("4711")));
//! assert_eq!(request.operation.read::<Share>(), None);
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Node,
    plugin::{self, Call, NativeView, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

/// Opens the share sheet of the platform, where the user chooses an app or a person:
/// `Share::text("A good tea").link("https://example.com").request().then_send(Event::Shared)`.
///
/// The answer comes when the sheet is open or closed. It does not say what the user chose,
/// because Android and iOS don't agree on that.
///
/// Some browsers have no share sheet, such as Firefox on a computer. The answer there is
/// [`PluginError::Unavailable`], so offer [`CopyText`] then.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Share {
    text: Option<String>,
    link: Option<String>,
}

impl Share {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            link: None,
        }
    }

    /// A link without a text. `url` starts with `https://`.
    pub fn only_link(url: impl Into<String>) -> Self {
        Self {
            text: None,
            link: Some(url.into()),
        }
    }

    /// Adds a link to the text. `url` starts with `https://`.
    #[must_use]
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.link = Some(url.into());
        self
    }
}

/// Puts a text on the clipboard: `CopyText::new("4711").request().then_send(Event::Copied)`.
///
/// Newer versions of Android show that something was copied. The other platforms don't, so your
/// app can say it with a [`Message`](everyrust_ui::Message).
///
/// Other apps can read the clipboard, so think twice before you copy a secret.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CopyText {
    text: String,
}

impl CopyText {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Opens a link in the app that the user has for it:
/// `OpenLink::to("https://example.com").request().then_send(Event::Opened)`.
///
/// `https:` opens the browser or the app of that site, `mailto:` a new mail, and `tel:` the
/// phone. The answer is [`PluginError::Unavailable`] if no app can open it, such as `tel:` on a
/// tablet.
///
/// If the link is not from you, check first where it leads.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct OpenLink {
    url: String,
}

impl OpenLink {
    pub fn to(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

/// Opens the page of this app in the settings of the device:
/// `OpenSettings {}.request().then_send(Event::Opened)`.
///
/// There the user can allow what they did not allow before, such as the camera. iOS starts the app
/// again if they change something. A browser has no such page, so there the answer is
/// [`PluginError::Unavailable`].
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct OpenSettings {}

macro_rules! call {
    ($call:ident, $name:literal, $web:ident) => {
        impl Call for $call {
            const NAME: &'static str = $name;
            type Output = ();

            #[cfg(target_arch = "wasm32")]
            fn run(self) -> impl Future<Output = Result<(), PluginError>> {
                web::$web(self)
            }
        }

        impl $call {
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
    };
}

call!(Share, "everyrust_share.share", share);
call!(CopyText, "everyrust_share.copy", copy);
call!(OpenLink, "everyrust_share.open", open);
call!(OpenSettings, "everyrust_share.settings", settings);

/// A button that gives the app the text on the clipboard.
///
/// This is the only way to read the clipboard, because the platforms protect it. iOS has its own
/// button for this, and asks no question when the user presses it. A browser can ask once.
///
/// Nothing happens if there is no text to paste.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PasteButton {
    label: String,
}

impl PasteButton {
    /// Makes a node of it. `label` is used in browsers. iOS and Android have their own word, in
    /// the language of the user.
    pub fn node<Event>(
        label: impl Into<String>,
        on_paste: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        let button = Self {
            label: label.into(),
        };
        plugin::node(&button, on_paste)
    }
}

impl NativeView for PasteButton {
    const NAME: &'static str = "everyrust_share.paste";
    type Event = String;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        web::paste_button(document)
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        element.set_text_content(Some(&self.label));
    }
}
