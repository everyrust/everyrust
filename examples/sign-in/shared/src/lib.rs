//! Signs in with Apple, Google or a passkey, and shows what comes back.
//!
//! **This app has no server, so nobody checks who the user is.** A server has to make the nonce
//! and the options of the passkeys, new each time, and to check each answer.

use everyrust_core::{App, Command, render::render};
use everyrust_sign_in::{
    AppleAccount, AppleButton, CreatePasskey, GoogleAccount, GoogleButton, SignOutOfGoogle,
    UsePasskey,
};
use everyrust_ui::{plugin::PluginError, prelude::*};

everyrust_ui::export_app!(SignIn);

// Put yours here. The readme says where they come from. None of them is a secret.
const GOOGLE_CLIENT_ID: &str = "1234-web.apps.googleusercontent.com";
/// It is in `apple/App/Info.plist` too.
const GOOGLE_IOS_CLIENT_ID: &str = "1234-ios.apps.googleusercontent.com";
const APPLE_SERVICES_ID: &str = "com.example.web";
const WEBSITE: &str = if cfg!(target_arch = "wasm32") {
    "localhost"
} else {
    "example.com"
};

/// From your server, and new each time.
const NONCE: &str = "made-by-your-server";

#[derive(Default)]
pub struct SignIn;

#[derive(Clone, Debug)]
pub enum Event {
    AppleDone(Result<AppleAccount, PluginError>),
    GoogleDone(Result<GoogleAccount, PluginError>),
    CreatePressed,
    UsePressed,
    PasskeyDone(Result<Option<String>, PluginError>),
    SignOutPressed,
    SignedOut(Result<(), PluginError>),
}

#[derive(Default)]
pub struct Model {
    /// What an app sends to its server.
    answer: Option<String>,
    error: Option<String>,
}

impl App for SignIn {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        let result = match event {
            Event::AppleDone(done) => done.map(|account| {
                let name = account.name.unwrap_or_else(|| "no name this time".into());
                Some(format!("Apple: {name}, {}", size(&account.id_token)))
            }),
            Event::GoogleDone(done) => {
                done.map(|account| Some(format!("Google: {}", size(&account.id_token))))
            }
            Event::PasskeyDone(done) => {
                done.map(|answer| answer.map(|answer| format!("Passkey: {answer}")))
            }
            Event::CreatePressed => {
                return CreatePasskey::new(creation_options())
                    .request()
                    .then_send(Event::PasskeyDone);
            }
            Event::UsePressed => {
                return UsePasskey::new(request_options())
                    .request()
                    .then_send(Event::PasskeyDone);
            }
            Event::SignOutPressed => {
                return SignOutOfGoogle {}.request().then_send(Event::SignedOut);
            }
            Event::SignedOut(done) => done.map(|()| None),
        };
        match result {
            Ok(answer) => {
                *model = Model {
                    answer,
                    error: None,
                }
            }
            Err(error) => model.error = Some(error.to_string()),
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        let apple = AppleButton::new(NONCE)
            .web(APPLE_SERVICES_ID, "https://example.com/signed-in")
            .node(Event::AppleDone);
        let google = GoogleButton::new(GOOGLE_CLIENT_ID, NONCE)
            .ios_client_id(GOOGLE_IOS_CLIENT_ID)
            .node(Event::GoogleDone);
        let mut content = Column::new()
            .child(apple)
            .child(google)
            .child(Button::new("Use a passkey", Event::UsePressed))
            .child(Button::new("Create a passkey", Event::CreatePressed));
        if let Some(error) = &model.error {
            content = content.child(Text::new(format!("Could not do it: {error}")));
        }
        if let Some(answer) = &model.answer {
            content = content
                .child(Text::new("For the server to check").headline())
                .child(Text::new(answer))
                .child(Button::new("Sign out", Event::SignOutPressed));
        }
        Screen::new("Sign in", content).into()
    }
}

fn size(token: &str) -> String {
    format!("a token of {} characters", token.len())
}

fn creation_options() -> String {
    format!(
        r#"{{"rp":{{"id":"{WEBSITE}","name":"Everyrust"}},
        "user":{{"id":"ZGVtYQ","name":"dema@example.com","displayName":"Dema"}},
        "challenge":"bWFkZS1ieS15b3VyLXNlcnZlcg",
        "pubKeyCredParams":[{{"type":"public-key","alg":-7}},{{"type":"public-key","alg":-257}}],
        "authenticatorSelection":{{"residentKey":"required","userVerification":"required"}}}}"#
    )
}

fn request_options() -> String {
    format!(
        r#"{{"rpId":"{WEBSITE}","challenge":"bWFkZS1ieS15b3VyLXNlcnZlcg",
        "userVerification":"required"}}"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_asks_for_a_passkey_and_shows_the_answer() {
        let mut model = Model::default();
        let mut command = SignIn.update(Event::UsePressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let asked = request.operation.read::<UsePasskey>().unwrap();
        assert!(asked.options().contains(r#""rpId":"example.com""#));

        let _ = SignIn.update(Event::PasskeyDone(Ok(Some("{}".into()))), &mut model);
        assert_eq!(model.answer.as_deref(), Some("Passkey: {}"));
        // The user closed the screen.
        let _ = SignIn.update(Event::PasskeyDone(Ok(None)), &mut model);
        assert_eq!((model.answer, model.error), (None, None));
    }
}
