use std::{fmt, future::Future};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use crate::web;

/// Makes a passkey for an account on your server, and keeps it on the device:
/// `CreatePasskey::new(options).request().then_send(Event::PasskeyCreated)`.
///
/// `options` is the JSON from your server for `navigator.credentials.create`, which each `WebAuthn`
/// library can make. The answer is the JSON for the server, which checks and keeps it, or `None`
/// if the user closes the screen.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct CreatePasskey {
    options: String,
}

/// Signs in with a passkey: `UsePasskey::new(options).request().then_send(Event::PasskeyUsed)`.
///
/// `options` is the JSON from your server for `navigator.credentials.get`. The answer is the JSON
/// for the server, **which has to check it**, or `None` if the user closes the screen. Some
/// platforms also say `None` if there is no passkey.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct UsePasskey {
    options: String,
}

/// Some libraries put it in `publicKey`, as the browser has it, and the platforms want it without.
fn without_public_key(options: String) -> String {
    let inside = serde_json::from_str::<serde_json::Value>(&options)
        .ok()
        .and_then(|mut options| Some(options.get_mut("publicKey")?.take()));
    inside.map_or(options, |inside| inside.to_string())
}

macro_rules! passkey_call {
    ($call:ident, $name:literal, $web:ident) => {
        impl $call {
            /// The options, as your server sent them.
            pub fn new(options: impl Into<String>) -> Self {
                Self {
                    options: without_public_key(options.into()),
                }
            }

            /// The options as JSON.
            #[must_use]
            pub fn options(&self) -> &str {
                &self.options
            }

            /// Ask the platform to do it.
            #[must_use]
            pub fn request<Effect, Event>(
                self,
            ) -> RequestBuilder<
                Effect,
                Event,
                impl Future<Output = Result<Option<String>, PluginError>>,
            >
            where
                Effect: Send + From<Request<PluginOperation>> + 'static,
                Event: Send + 'static,
            {
                plugin::request(self)
            }
        }

        impl Call for $call {
            const NAME: &'static str = $name;
            type Output = Option<String>;

            #[cfg(target_arch = "wasm32")]
            fn run(self) -> impl Future<Output = Result<Option<String>, PluginError>> {
                web::$web(self.options)
            }
        }

        impl fmt::Debug for $call {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(stringify!($call)).finish_non_exhaustive()
            }
        }
    };
}

passkey_call!(
    CreatePasskey,
    "everyrust_sign_in.create_passkey",
    create_passkey
);
passkey_call!(UsePasskey, "everyrust_sign_in.use_passkey", use_passkey);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_can_be_in_public_key() {
        let plain = r#"{"challenge":"AAAA"}"#;
        assert_eq!(UsePasskey::new(plain).options(), plain);
        let inside = r#"{"publicKey":{"challenge":"AAAA"}}"#;
        assert_eq!(UsePasskey::new(inside).options(), plain);
        // The platform says what is wrong with it.
        assert_eq!(CreatePasskey::new("no json").options(), "no json");
    }
}
