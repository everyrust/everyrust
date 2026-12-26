use std::{fmt, future::Future};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Node,
    plugin::{self, Call, NativeView, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use crate::web;

/// What the button says. The platforms write it in the language of the user.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    SignIn,
    SignUp,
    Continue,
}

/// What the native side of a button sends. It has no account and no error if this is not
/// available.
#[derive(Serialize, Deserialize)]
pub struct Outcome<Account> {
    pub(crate) account: Option<Account>,
    pub(crate) error: Option<String>,
}

impl<Account> Outcome<Account> {
    fn into_result(self) -> Result<Account, PluginError> {
        match (self.account, self.error) {
            (Some(account), _) => Ok(account),
            (None, Some(error)) => Err(PluginError::Failed(error)),
            (None, None) => Err(PluginError::Unavailable),
        }
    }
}

/// Apple's button: `AppleButton::new(nonce).node(Event::AppleDone)`.
///
/// If the user closes the screen, there is no event. **Android shows nothing here,** because Apple
/// has no button and no library for it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct AppleButton {
    pub(crate) label: Label,
    pub(crate) nonce: String,
    pub(crate) web: Option<AppleWeb>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct AppleWeb {
    pub(crate) services_id: String,
    pub(crate) redirect_url: String,
}

impl AppleButton {
    /// `nonce` is a random text that your server makes for this sign-in, and uses once. It comes
    /// back in the token, so that nobody can use an old token again.
    pub fn new(nonce: impl Into<String>) -> Self {
        Self {
            label: Label::SignIn,
            nonce: nonce.into(),
            web: None,
        }
    }

    /// Says "Sign up with Apple".
    #[must_use]
    pub const fn sign_up(mut self) -> Self {
        self.label = Label::SignUp;
        self
    }

    /// Says "Continue with Apple".
    #[must_use]
    pub const fn or_continue(mut self) -> Self {
        self.label = Label::Continue;
        self
    }

    /// What a browser needs: the Services ID, and an address of your website that you have given to
    /// Apple with it. Without this, a browser shows nothing.
    #[must_use]
    pub fn web(mut self, services_id: impl Into<String>, redirect_url: impl Into<String>) -> Self {
        self.web = Some(AppleWeb {
            services_id: services_id.into(),
            redirect_url: redirect_url.into(),
        });
        self
    }

    /// The button. The event comes when the user has signed in, or when it did not work.
    pub fn node<Event>(
        &self,
        on_done: impl Fn(Result<AppleAccount, PluginError>) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        plugin::node(self, move |done: Outcome<_>| on_done(done.into_result()))
    }
}

impl NativeView for AppleButton {
    const NAME: &'static str = "everyrust_sign_in.apple";
    type Event = Outcome<AppleAccount>;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        document.create_element("div")
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::apple_button(self, element);
    }
}

/// What Apple gives when the user signs in.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct AppleAccount {
    /// Your server checks it, and finds the id of the user in it, as `sub`.
    pub id_token: String,
    /// Your server can change it for tokens of Apple. It works once, and for five minutes.
    pub code: String,
    /// **Apple gives the name only the first time** that the user signs in to your app, so keep it.
    /// The user can change it before, so it proves nothing.
    pub name: Option<String>,
    /// Only the first time, too. Better take the address from the token, which has it each time.
    pub email: Option<String>,
}

// The token must not get into a log.
impl fmt::Debug for AppleAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppleAccount").finish_non_exhaustive()
    }
}

/// Google's button: `GoogleButton::new(client_id, nonce).node(Event::GoogleDone)`.
///
/// If the user closes the screen, there is no event.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GoogleButton {
    pub(crate) label: Label,
    pub(crate) client_id: String,
    pub(crate) ios_client_id: Option<String>,
    pub(crate) nonce: String,
}

impl GoogleButton {
    /// `client_id` is the one of the type "Web application", on each platform: it says that the
    /// token is for your server. It is not a secret.
    ///
    /// `nonce` is a random text that your server makes for this sign-in, and uses once. It comes
    /// back in the token, so that nobody can use an old token again.
    pub fn new(client_id: impl Into<String>, nonce: impl Into<String>) -> Self {
        Self {
            label: Label::SignIn,
            client_id: client_id.into(),
            ios_client_id: None,
            nonce: nonce.into(),
        }
    }

    /// The client id of the type "iOS", which iOS needs too.
    #[must_use]
    pub fn ios_client_id(mut self, id: impl Into<String>) -> Self {
        self.ios_client_id = Some(id.into());
        self
    }

    /// Says "Sign up with Google". On iOS, Google's button always says "Sign in with Google".
    #[must_use]
    pub const fn sign_up(mut self) -> Self {
        self.label = Label::SignUp;
        self
    }

    /// Says "Continue with Google". On iOS, Google's button always says "Sign in with Google".
    #[must_use]
    pub const fn or_continue(mut self) -> Self {
        self.label = Label::Continue;
        self
    }

    /// The button. The event comes when the user has signed in, or when it did not work.
    pub fn node<Event>(
        &self,
        on_done: impl Fn(Result<GoogleAccount, PluginError>) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        plugin::node(self, move |done: Outcome<_>| on_done(done.into_result()))
    }
}

impl NativeView for GoogleButton {
    const NAME: &'static str = "everyrust_sign_in.google";
    type Event = Outcome<GoogleAccount>;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        document.create_element("div")
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::google_button(self, element);
    }
}

/// What Google gives when the user signs in.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GoogleAccount {
    /// Your server checks it, and finds the id of the user in it, as `sub`, with the name, the
    /// address and the picture.
    pub id_token: String,
}

// The token must not get into a log.
impl fmt::Debug for GoogleAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GoogleAccount").finish_non_exhaustive()
    }
}

/// Do this when the user signs out, so that the device forgets which account it was:
/// `SignOutOfGoogle {}.request().then_send(Event::SignedOut)`. Your server ends its session itself.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignOutOfGoogle {}

impl SignOutOfGoogle {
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

impl Call for SignOutOfGoogle {
    const NAME: &'static str = "everyrust_sign_in.sign_out_of_google";
    type Output = ();

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<(), PluginError>> {
        std::future::ready(web::sign_out_of_google())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Result<GoogleAccount, PluginError> {
        let done: Outcome<GoogleAccount> = serde_json::from_str(json).unwrap();
        done.into_result()
    }

    #[test]
    fn swift_and_kotlin_send_these() {
        let account = GoogleAccount {
            id_token: "a.b.c".into(),
        };
        assert_eq!(read(r#"{"account":{"id_token":"a.b.c"}}"#), Ok(account));
        assert_eq!(
            read(r#"{"account":null,"error":"no network"}"#),
            Err(PluginError::Failed("no network".into()))
        );
        assert_eq!(read("{}"), Err(PluginError::Unavailable));
    }

    #[test]
    fn a_token_is_not_in_the_log() {
        let account = AppleAccount {
            id_token: "secret".into(),
            code: "secret".into(),
            name: Some("secret".into()),
            email: None,
        };
        assert!(!format!("{account:?}").contains("secret"));
    }
}
