//! Signs in with Apple, Google, a passkey or a browser, and shows what comes back. It also shows a
//! web page inside the screen.
//!
//! **This app has no server, so nobody checks who the user is.** A server has to make the nonce
//! and the options of the passkeys, new each time, and to check each answer.

use everyrust_core::{App, Command, render::render};
use everyrust_sign_in::{
    AppleAccount, AppleButton, CreatePasskey, GoogleAccount, GoogleButton, SignOutOfGoogle,
    UsePasskey,
};
use everyrust_ui::{plugin::PluginError, prelude::*};
use everyrust_web_view::{BrowserSignIn, PageEvent, SignInError, WebPage};

everyrust_ui::export_app!(SignIn, link = Event::LinkOpened);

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

/// A pretend OAuth server of `WireMock`, which takes any email and password. Yours has a `client_id`
/// for the app, and knows its `redirect_uri`.
const OAUTH: &str = "https://oauth.wiremockapi.cloud/oauth/authorize?response_type=code&scope=openid&client_id=everyrust";
/// The website sends the user back with this. On Android, it is also in `AndroidManifest.xml`.
const SCHEME: &str = "com.everyrust.examples.signin";
/// Random and new each time, and kept until the answer comes, in a real app.
const STATE: &str = "made-by-the-app";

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
    BrowserPressed,
    BrowserDone(Result<Link, SignInError>),
    /// In a browser, the website sends the user back with a link to the app.
    LinkOpened(Link),
    PagePressed,
    Page(PageEvent),
}

#[derive(Default)]
pub struct Model {
    /// What an app sends to its server.
    answer: Option<String>,
    error: Option<String>,
    is_page_open: bool,
    /// What happened in the page.
    page: Option<String>,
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
            Event::BrowserPressed => {
                let url = format!("{OAUTH}&state={STATE}&redirect_uri={}", redirect_uri());
                return BrowserSignIn::new(url, SCHEME)
                    .request()
                    .then_send(Event::BrowserDone);
            }
            Event::LinkOpened(link) if link.path() == ["signed-in"] => {
                return self.update(Event::BrowserDone(BrowserSignIn::check(link, STATE)), model);
            }
            Event::LinkOpened(_) => return render(),
            Event::BrowserDone(done) => {
                match done {
                    // Your server changes the code for a token.
                    Ok(link) => {
                        let code = link.query("code").unwrap_or("none");
                        model.answer = Some(format!("Browser: the code {code}"));
                        model.error = None;
                    }
                    Err(error) => model.error = Some(error.to_string()),
                }
                return render();
            }
            Event::PagePressed => {
                model.is_page_open = !model.is_page_open;
                return render();
            }
            Event::Page(event) => {
                model.page = Some(match event {
                    PageEvent::Loaded { url, title } => format!("Loaded {title} {url}"),
                    PageEvent::Blocked { url } => format!("Not in the app: {url}"),
                    PageEvent::Failed { message, .. } => format!("Could not load it: {message}"),
                });
                return render();
            }
        };
        match result {
            Ok(answer) => {
                model.answer = answer;
                model.error = None;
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
            .child(Button::new("Create a passkey", Event::CreatePressed))
            .child(Button::new("Sign in with a browser", Event::BrowserPressed));
        if let Some(error) = &model.error {
            content = content.child(Text::new(format!("Could not do it: {error}")));
        }
        if let Some(answer) = &model.answer {
            content = content
                .child(Text::new("For the server to check").headline())
                .child(Text::new(answer))
                .child(Button::new("Sign out", Event::SignOutPressed));
        }
        let label = if model.is_page_open {
            "Close the page"
        } else {
            "Show a page"
        };
        content = content.child(Button::new(label, Event::PagePressed));
        if model.is_page_open {
            content = content.child(
                WebPage::new("https://example.com", "Example")
                    .height(320)
                    .node(Event::Page),
            );
            if let Some(page) = &model.page {
                content = content.child(Text::new(page).caption());
            }
        }
        Screen::new("Sign in", content).into()
    }
}

/// Where the website sends the user back to, which is also in the URL. A browser comes back to the
/// address of this app, and iOS and Android to the scheme.
fn redirect_uri() -> String {
    #[cfg(target_arch = "wasm32")]
    let start = web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let start = format!("{SCHEME}:");
    format!("{start}/signed-in")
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

    #[test]
    fn the_browser_sends_back_a_code_with_our_state() {
        let mut model = Model::default();
        let mut command = SignIn.update(Event::BrowserPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert!(request.operation.read::<BrowserSignIn>().is_some());

        let link = |url: &str| url.parse().unwrap();
        let back = link("https://localhost/signed-in?code=4711&state=made-by-the-app");
        let _ = SignIn.update(Event::LinkOpened(back), &mut model);
        assert_eq!(model.answer.as_deref(), Some("Browser: the code 4711"));

        let other = link("https://localhost/signed-in?code=1&state=somebody-else");
        let _ = SignIn.update(Event::LinkOpened(other), &mut model);
        assert_eq!(
            model.error.as_deref(),
            Some("the link is not the answer to this sign-in")
        );

        let _ = SignIn.update(Event::BrowserDone(Err(SignInError::Cancelled)), &mut model);
        assert_eq!(model.error.as_deref(), Some("the sign-in was cancelled"));
    }
}
