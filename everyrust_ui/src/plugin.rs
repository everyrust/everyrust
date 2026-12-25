//! Lets a library add native work and native views, without a change to Everyrust.
//!
//! A plugin has a part in Rust, with a type for each [`Call`] and each [`NativeView`]. Its parts
//! in Swift and Kotlin do the work under the same names, and the app adds them where it starts:
//! `EveryrustApp(plugins: [...])`. In a browser, the part in Rust does the work itself, so the
//! app adds nothing there.
//!
//! ```
//! use everyrust_ui::plugin::{self, Call, PluginError};
//! # use everyrust_core::Command;
//! # use everyrust_ui::UiEffect;
//! use serde::{Deserialize, Serialize};
//!
//! /// What the native side gets.
//! #[derive(Serialize, Deserialize)]
//! struct BatteryLevel {}
//!
//! impl Call for BatteryLevel {
//!     const NAME: &'static str = "battery.level";
//!     type Output = u8;
//! }
//!
//! enum Event {
//!     LevelRead(Result<u8, PluginError>),
//! }
//!
//! # let command: Command<UiEffect, Event> =
//! plugin::request(BatteryLevel {}).then_send(Event::LevelRead)
//! # ;
//! ```
//!
//! [Plugins](https://github.com/everyrust/everyrust/blob/main/docs/plugins.md) has the parts in
//! Swift and Kotlin.

use std::fmt;
use std::future::Future;

use base64::{Engine, prelude::BASE64_STANDARD};
use everyrust_core::{Command, Request, capability::Operation, command::RequestBuilder};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{DeserializeOwned, Error as _},
};
use thiserror::Error;

use crate::node::{Handler, Node, Widget};

/// Work that the native side of a plugin does. The fields are what it needs to know.
///
/// Everything crosses as JSON, so the types in Swift and Kotlin have the same names for the
/// fields.
pub trait Call: Serialize + DeserializeOwned + Send + 'static {
    /// The same as in Swift and Kotlin. Start it with the name of your plugin, so that no other
    /// plugin has it.
    const NAME: &'static str;

    /// What the native side answers. Use `()` if there is nothing to say.
    type Output: Serialize + DeserializeOwned + Send + 'static;

    /// Does the work in a browser. Without this, the answer there is
    /// [`PluginError::Unavailable`].
    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Self::Output, PluginError>> {
        async { Err(PluginError::Unavailable) }
    }
}

/// Why the native side of a plugin did not do the work.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PluginError {
    /// The platform can't do this, or the app did not add the plugin where it starts. In the
    /// second case, the log of the platform says so.
    #[error("this is not available here")]
    Unavailable,
    /// The user did not allow it, now or before. The platforms don't ask again, so say what it is
    /// for, and that the user can allow it in the settings.
    #[error("this is not allowed")]
    Denied,
    #[error("{0}")]
    Failed(String),
}

#[cfg(target_arch = "wasm32")]
impl From<wasm_bindgen::JsValue> for PluginError {
    fn from(error: wasm_bindgen::JsValue) -> Self {
        Self::Failed(crate::web::text_of(&error).1)
    }
}

/// Ask the native side to do `call`.
#[must_use]
#[allow(clippy::needless_pass_by_value)] // It reads better without a `&`.
pub fn request<C, Effect, Event>(
    call: C,
) -> RequestBuilder<Effect, Event, impl Future<Output = Result<C::Output, PluginError>>>
where
    C: Call,
    Effect: Send + From<Request<PluginOperation>> + 'static,
    Event: Send + 'static,
{
    Command::request_from_shell(PluginOperation::new(&call)).map(|result| {
        serde_json::from_str(&result?).map_err(|error| {
            PluginError::Failed(format!("{} gave a wrong answer: {error}", C::NAME))
        })
    })
}

/// The request that [`request`] makes. Both the input and the answer are JSON.
#[derive(Clone)]
pub struct PluginOperation {
    pub name: String,
    pub input: String,
    #[cfg(target_arch = "wasm32")]
    pub(crate) run: Run,
}

impl PluginOperation {
    fn new<C: Call>(call: &C) -> Self {
        Self {
            name: C::NAME.into(),
            input: to_json(call),
            #[cfg(target_arch = "wasm32")]
            run: Run::of::<C>(),
        }
    }

    /// For the test of an app: the call, if it is a `C`.
    #[must_use]
    pub fn read<C: Call>(&self) -> Option<C> {
        let is_it = self.name == C::NAME;
        is_it.then(|| serde_json::from_str(&self.input).ok())?
    }
}

impl fmt::Debug for PluginOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The input can be a secret.
        f.debug_struct("PluginOperation")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Operation for PluginOperation {
    type Output = Result<String, PluginError>;
}

/// The bytes of a file, for the fields and the answer of a [`Call`]. They are base64 in JSON,
/// which is what `Data` is in Swift. In Kotlin, use a `String` and `android.util.Base64`.
#[derive(Clone, PartialEq, Eq)]
pub struct Bytes(pub Vec<u8>);

impl fmt::Debug for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bytes({})", self.0.len())
    }
}

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = BASE64_STANDARD.decode(text);
        bytes.map(Self).map_err(D::Error::custom)
    }
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("a plugin uses only types that JSON supports")
}

/// A view that the native side of a plugin draws. The fields are what it shows.
///
/// Use the platform's own control for it. [`node`] makes a node of it.
pub trait NativeView: Serialize + DeserializeOwned + 'static {
    /// The same as in Swift and Kotlin. Start it with the name of your plugin, so that no other
    /// plugin has it.
    const NAME: &'static str;

    /// What the user can do with it.
    type Event: Serialize + DeserializeOwned;

    /// Makes the element in a browser, once. [`update`](Self::update) comes right after it, so
    /// this only has to do what never changes, such as to listen. Use [`send`] when the user
    /// does something.
    ///
    /// A `button` with the class `er-button` looks like the other buttons.
    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue>;

    /// Shows the fields in the element that [`create`](Self::create) made.
    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element);
}

/// A node with the view of a plugin. `on_event` makes an event of what the user did.
pub fn node<V: NativeView, Event>(
    view: &V,
    on_event: impl Fn(V::Event) -> Event + Send + Sync + 'static,
) -> Node<Event> {
    let mut node = Node::new(Widget::Plugin {
        name: V::NAME.into(),
        input: to_json(view),
        #[cfg(target_arch = "wasm32")]
        web: WebView::of::<V>(),
    });
    node.handler = Some(Handler::Plugin(Box::new(move |output| {
        serde_json::from_str(output).map(&on_event)
    })));
    node
}

#[cfg(target_arch = "wasm32")]
pub use web::send;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::{Run, WebView};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::{fmt, future::Future, pin::Pin};

    use wasm_bindgen::JsValue;
    use web_sys::{CustomEvent, CustomEventInit, Document, Element};

    use super::{Call, NativeView, PluginError, to_json};
    use crate::web::PLUGIN_EVENT;

    type Answer = Pin<Box<dyn Future<Output = Result<String, PluginError>>>>;

    /// How a call is done in a browser.
    #[derive(Clone, Copy)]
    pub struct Run(pub fn(String) -> Answer);

    impl Run {
        pub fn of<C: Call>() -> Self {
            Self(|input| {
                Box::pin(async move {
                    let call: C = serde_json::from_str(&input)
                        .map_err(|error| PluginError::Failed(error.to_string()))?;
                    call.run().await.map(|output| to_json(&output))
                })
            })
        }
    }

    impl fmt::Debug for Run {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Run")
        }
    }

    /// How a view is drawn in a browser.
    #[derive(Clone, Copy)]
    pub struct WebView {
        pub create: fn(&Document) -> Result<Element, JsValue>,
        pub update: fn(&str, &Element),
    }

    impl WebView {
        pub fn of<V: NativeView>() -> Self {
            Self {
                create: V::create,
                update: |input, element| {
                    if let Ok(view) = serde_json::from_str::<V>(input) {
                        view.update(element);
                    }
                },
            }
        }
    }

    impl fmt::Debug for WebView {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("WebView")
        }
    }

    // The name says which view it is.
    impl PartialEq for WebView {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl Eq for WebView {}

    /// The user did something with the view that `element` is a part of.
    pub fn send<V: NativeView>(element: &Element, event: &V::Event) {
        let options = CustomEventInit::new();
        options.set_detail(&to_json(event).into());
        if let Ok(event) = CustomEvent::new_with_event_init_dict(PLUGIN_EVENT, &options) {
            let _ = element.dispatch_event(&event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Bytes;

    #[test]
    fn bytes_are_base64() {
        let bytes: Bytes = serde_json::from_str(r#""/9j/""#).unwrap();
        assert_eq!(bytes, Bytes(vec![0xFF, 0xD8, 0xFF]));
        assert_eq!(serde_json::to_string(&bytes).unwrap(), r#""/9j/""#);
        // Swift can write a slash like this.
        assert_eq!(serde_json::from_str::<Bytes>(r#""\/9j\/""#).unwrap(), bytes);
    }
}
