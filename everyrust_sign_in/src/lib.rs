//! Sign-in with Apple, with Google and with passkeys, as a plugin of Everyrust.
//!
//! The buttons are those of Apple and Google. They give the app a token, and **your server has to
//! check it**: the app can't know if it is real. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_sign_in) says what to set
//! up, and what the server does.
//!
//! ```
//! use everyrust_sign_in::{AppleAccount, AppleButton, GoogleAccount, GoogleButton};
//! use everyrust_ui::plugin::PluginError;
//! use everyrust_ui::prelude::*;
//!
//! enum Event {
//!     AppleDone(Result<AppleAccount, PluginError>),
//!     GoogleDone(Result<GoogleAccount, PluginError>),
//! }
//!
//! /// The nonce comes from your server.
//! fn buttons(nonce: &str) -> Column<Event> {
//!     Column::new()
//!         .child(AppleButton::new(nonce).node(Event::AppleDone))
//!         .child(GoogleButton::new("1234.apps.googleusercontent.com", nonce).node(Event::GoogleDone))
//! }
//! ```

mod button;
mod passkey;
#[cfg(target_arch = "wasm32")]
mod web;

#[doc(hidden)]
pub use button::Outcome;
pub use button::{AppleAccount, AppleButton, GoogleAccount, GoogleButton, SignOutOfGoogle};
pub use passkey::{CreatePasskey, UsePasskey};
