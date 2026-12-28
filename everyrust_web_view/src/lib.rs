//! A web page inside a screen, and sign-in through a browser, as a plugin of Everyrust.
//!
//! [`WebPage`] shows a page of a website, such as your terms, in the web view of the platform.
//! [`BrowserSignIn`] lets the user sign in on the website of another service, such as with OAuth,
//! in the browser of the platform, and gives the app the link that the website sends back.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_web_view) says how to
//! add it to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! use everyrust_web_view::{BrowserSignIn, SignInError};
//!
//! enum Event {
//!     SignedIn(Result<Link, SignInError>),
//! }
//!
//! let sign_in = BrowserSignIn::new("https://example.com/authorize?client_id=1", "com.example.app");
//! let mut command: Command<UiEffect, Event> = sign_in.clone().request().then_send(Event::SignedIn);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(sign_in));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Link, Node, View,
    plugin::{self, Call, NativeView, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// A page of a website inside a screen, in the web view of the platform:
/// `WebPage::new("https://example.com/terms", "Our terms").node(Event::Page)`.
///
/// It takes all the free width, and is 480 points high, or what you set with
/// [`height`](Self::height). If `url` changes, it opens the new one.
///
/// The page stays on the website of `url`. If the user follows a link to another one, the page
/// stays where it is and you get [`PageEvent::Blocked`], so that you can open that link in the
/// browser, with `OpenLink` of `everyrust_share`. [`allow`](Self::allow) adds more websites.
///
/// **Only show pages that you trust.** They run JavaScript, and the user can't see the address.
/// For a page of somebody else, open it with `OpenLink`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WebPage {
    url: String,
    label: String,
    hosts: Vec<String>,
    height: u16,
}

impl WebPage {
    /// `url` starts with `https://`, or `http://`. With another scheme, such as `file:`, the view
    /// stays empty. `label` says what the page is, for a screen reader in a browser, such as
    /// "Our terms".
    pub fn new(url: impl Into<String>, label: impl Into<String>) -> Self {
        let url = url.into();
        let hosts = host_of(&url).into_iter().collect();
        Self {
            url,
            label: label.into(),
            hosts,
            height: 480,
        }
    }

    /// The page can also go to this website, such as `"login.example.com"`. It includes the
    /// websites below it, such as `"www.login.example.com"`.
    #[must_use]
    pub fn allow(mut self, host: impl Into<String>) -> Self {
        let host = host.into().to_ascii_lowercase();
        if !host.is_empty() && !self.hosts.contains(&host) {
            self.hosts.push(host);
        }
        self
    }

    /// How high the page is, in points. The page scrolls inside it.
    #[must_use]
    pub const fn height(mut self, points: u16) -> Self {
        self.height = points;
        self
    }

    /// Whether the page can go to `url`. iOS and Android ask this for each link that the user
    /// follows. A browser can't, because the page is of another website.
    #[must_use]
    pub fn allows(&self, url: &str) -> bool {
        let Ok(url) = Url::parse(url) else {
            return false;
        };
        let host = url.host_str().unwrap_or_default();
        matches!(url.scheme(), "https" | "http")
            && self.hosts.iter().any(|allowed| {
                host == allowed
                    || host
                        .strip_suffix(allowed.as_str())
                        .is_some_and(|below| below.ends_with('.'))
            })
    }

    /// The node. `on_event` makes an event of what happens in the page.
    pub fn node<Event>(
        &self,
        on_event: impl Fn(PageEvent) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        plugin::node(self, on_event).fill()
    }
}

/// The `sandbox` of the `<iframe>` for `url`, in a page at `app_origin`, such as
/// `https://example.com`.
///
/// A page of another origin keeps its own, so that its scripts and cookies work, and the browser
/// keeps it away from the app. A page of the app's own origin gets none of its own, because it
/// could reach into the app with it. So could a link that isn't one.
#[cfg(any(target_arch = "wasm32", test))]
fn frame_sandbox(url: &str, app_origin: &str) -> &'static str {
    let own = Url::parse(url).map_or(true, |url| {
        let origin = url.origin();
        !origin.is_tuple() || origin.ascii_serialization() == app_origin
    });
    if own {
        "allow-scripts allow-forms allow-popups allow-popups-to-escape-sandbox"
    } else {
        "allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
    }
}

/// The host of `url`, such as `example.com`, in small letters.
fn host_of(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    url.host_str().map(str::to_ascii_lowercase)
}

/// What happens in a [`WebPage`].
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageEvent {
    /// A page is there, after the start and after each link that the user followed.
    ///
    /// A browser can't say which page or its title, because it is of another website. There,
    /// `url` is the one that you gave, and `title` is empty.
    Loaded { url: String, title: String },
    /// The user followed a link to a website that the page may not show, or to an app, such as
    /// `mailto:`. The page stays where it is.
    Blocked { url: String },
    /// The page could not be loaded, such as without a network.
    Failed { url: String, message: String },
}

impl NativeView for WebPage {
    const NAME: &'static str = "everyrust_web_view.page";
    type Event = PageEvent;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        web::frame(document)
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::update_frame(self, element);
    }
}

/// Lets the user sign in on a website, in the browser of the platform:
/// `BrowserSignIn::new(url, "com.example.app").request().then_send(Event::SignedIn)`.
///
/// The answer is the link that the website sends the user back with, such as with the `code` and
/// `state` of OAuth. `url` is the page of the website where the user signs in. It names where to send the user
/// back, such as `redirect_uri=com.example.app:/signed-in`, with a scheme of your app:
/// `callback_scheme`. iOS and Android come back to the app when the website opens a link with it.
///
/// The browser shows the address, and the user's passwords and accounts there. Your app never sees
/// them. Use this for OAuth, and not [`WebPage`], which the website may refuse.
///
/// **In a browser,** the page of the app goes to `url`, and does not answer. The website then opens
/// your app again with the link, which your app gets as its `link` event (see
/// [`export_app!`](everyrust_ui::export_app)). Give that to [`BrowserSignIn::check`]. The
/// `redirect_uri` there is an address of your website, and not a scheme.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct BrowserSignIn {
    url: String,
    callback_scheme: String,
    ephemeral: bool,
}

impl BrowserSignIn {
    /// `callback_scheme` is without `:`, such as `"com.example.app"`.
    pub fn new(url: impl Into<String>, callback_scheme: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            callback_scheme: callback_scheme.into(),
            ephemeral: false,
        }
    }

    /// The browser forgets the sign-in afterwards, and does not use one from before. The user then
    /// signs in each time. Without this, iOS asks the user first if the app may use the website.
    #[must_use]
    pub const fn private(mut self) -> Self {
        self.ephemeral = true;
        self
    }

    /// Ask the platform to do it. The answer is the link that the website sent the user back with.
    ///
    /// If `url` has a `state`, as OAuth does, the answer must have the same one. Else it is
    /// [`SignInError::NotOurs`]. The answer must also have the `callback_scheme`.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Link, SignInError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        let state = state_of(&self.url);
        let scheme = self.callback_scheme.clone();
        plugin::request(self).map(move |result| match result {
            Ok(Some(url)) => {
                let link: Link = url.parse().map_err(|_| SignInError::NotALink(url))?;
                let is_ours = Url::parse(link.url())
                    .is_ok_and(|url| url.scheme().eq_ignore_ascii_case(&scheme));
                if !is_ours {
                    return Err(SignInError::NotOurs);
                }
                answer(link, state.as_deref())
            }
            Ok(None) => Err(SignInError::Cancelled),
            Err(error) => Err(SignInError::Plugin(error)),
        })
    }

    /// Whether `link` is the answer to the sign-in that you started with `state`, and whether the
    /// website said yes.
    ///
    /// Use it in a browser, for the link that the app gets when the website opens it again. Keep
    /// the `state` in [`Storage`](everyrust_ui::Storage) before you start, because the app starts
    /// from the beginning then. The answer of [`request`](Self::request) has been checked.
    ///
    /// # Errors
    ///
    /// [`SignInError::NotOurs`] if the `state` in `link` is another one, and
    /// [`SignInError::Refused`] with what the website said, such as `access_denied`.
    pub fn check(link: Link, state: &str) -> Result<Link, SignInError> {
        answer(link, Some(state))
    }
}

/// The `state` in the link to the website, if it has one.
fn state_of(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let state = url.query_pairs().find(|(name, _)| name == "state");
    state.map(|(_, value)| value.into_owned())
}

/// Checks the `state` first, because a website also sends it with an error.
fn answer(link: Link, state: Option<&str>) -> Result<Link, SignInError> {
    if state.is_some_and(|state| link.query("state") != Some(state)) {
        return Err(SignInError::NotOurs);
    }
    match link.query("error") {
        Some(error) => Err(SignInError::Refused {
            error: error.to_owned(),
            description: link.query("error_description").map(str::to_owned),
        }),
        None => Ok(link),
    }
}

impl Call for BrowserSignIn {
    const NAME: &'static str = "everyrust_web_view.sign_in";
    /// `None` if the user closed the browser.
    type Output = Option<String>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Option<String>, PluginError>> {
        web::sign_in(self)
    }
}

/// Why the user is not signed in.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignInError {
    /// The user closed the browser before they were done.
    #[error("the sign-in was cancelled")]
    Cancelled,
    /// The website sent the user back with an error, such as `access_denied` if they said no.
    #[error("the website said no: {error}")]
    Refused {
        error: String,
        description: Option<String>,
    },
    /// The website sent the user back with something that is not a link.
    #[error("the website sent back no link: {0}")]
    NotALink(String),
    /// The link is not the answer to this sign-in: its `state` or scheme is another one. Somebody
    /// else may have started it.
    #[error("the link is not the answer to this sign-in")]
    NotOurs,
    /// The platform could not do it. `Unavailable` also means that the app has not added the
    /// plugin.
    #[error(transparent)]
    Plugin(PluginError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_stays_on_its_website_and_those_below_it() {
        let page = WebPage::new("https://Example.com/terms", "Terms").allow("login.example.org");
        assert!(page.allows("https://example.com/privacy"));
        assert!(page.allows("https://www.example.com/"));
        assert!(page.allows("https://a.login.example.org/"));
        assert!(!page.allows("https://example.org/"));
        assert!(!page.allows("https://badexample.com/"));
        assert!(!page.allows("https://example.com.evil.net/"));
        assert!(!page.allows("mailto:tea@example.com"));
        assert!(!page.allows("javascript:alert(1)"));
        assert!(!page.allows("not a link"));
    }

    #[test]
    fn a_frame_of_the_apps_own_origin_gets_no_origin() {
        let app = "https://example.com";
        let own = frame_sandbox("https://Example.com:443/terms", app);
        assert!(own.contains("allow-scripts"));
        assert!(!own.contains("allow-same-origin"));
        let local = frame_sandbox("http://localhost:8080/help", "http://localhost:8080");
        assert!(!local.contains("allow-same-origin"));
        assert!(!frame_sandbox("javascript:alert(1)", app).contains("allow-same-origin"));
        assert!(frame_sandbox("https://example.com:8443/", app).contains("allow-same-origin"));
        assert!(frame_sandbox("https://help.example.com/", app).contains("allow-same-origin"));
        assert!(frame_sandbox("http://example.com/", app).contains("allow-same-origin"));
        assert!(!frame_sandbox("not a link", app).contains("allow-same-origin"));
    }

    #[test]
    fn the_native_side_gets_the_hosts_in_small_letters() {
        let page = WebPage::new("https://Example.com", "Start")
            .allow("Shop.example.com")
            .allow("shop.example.com")
            .height(300);
        let json = serde_json::to_string(&page).unwrap();
        assert_eq!(
            json,
            r#"{"url":"https://Example.com","label":"Start","hosts":["example.com","shop.example.com"],"height":300}"#
        );
    }

    #[test]
    fn events_come_with_their_kind() {
        let loaded: PageEvent =
            serde_json::from_str(r#"{"kind":"loaded","url":"https://a.b/","title":"A"}"#).unwrap();
        assert_eq!(
            loaded,
            PageEvent::Loaded {
                url: "https://a.b/".into(),
                title: "A".into()
            }
        );
        // Swift leaves out what is `nil`, and Kotlin writes `null`.
        let blocked: PageEvent =
            serde_json::from_str(r#"{"kind":"blocked","url":"tel:123","title":null}"#).unwrap();
        assert_eq!(
            blocked,
            PageEvent::Blocked {
                url: "tel:123".into()
            }
        );
    }

    /// What the app gets if the platform answers `output`, for a link with the state `x`.
    fn answer_to(output: Result<Option<&str>, PluginError>) -> Result<Link, SignInError> {
        answer_for(
            "https://example.com/authorize?client_id=1&state=x&redirect_uri=x",
            output,
        )
    }

    fn answer_for(
        url: &str,
        output: Result<Option<&str>, PluginError>,
    ) -> Result<Link, SignInError> {
        use everyrust_core::Command;
        use everyrust_ui::UiEffect;

        let sign_in = BrowserSignIn::new(url, "com.example.app");
        let mut command: Command<UiEffect, Result<Link, SignInError>> =
            sign_in.request().then_send(|result| result);
        let mut request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let output = output.map(|url| serde_json::to_string(&url).unwrap());
        request.resolve(output).unwrap();
        command.events().next().unwrap()
    }

    #[test]
    fn the_answer_is_the_link_or_why_not() {
        let link = answer_to(Ok(Some("com.example.app:/signed-in?code=4711&state=x"))).unwrap();
        assert_eq!(
            (link.query("code"), link.query("state")),
            (Some("4711"), Some("x"))
        );
        // The scheme is the same in other letters.
        assert!(answer_to(Ok(Some("COM.example.app:/signed-in?code=1&state=x"))).is_ok());

        assert_eq!(answer_to(Ok(None)), Err(SignInError::Cancelled));
        assert_eq!(
            answer_to(Ok(Some(
                "com.example.app:/signed-in?error=access_denied&state=x"
            ))),
            Err(SignInError::Refused {
                error: "access_denied".into(),
                description: None
            })
        );
        assert_eq!(
            answer_to(Ok(Some("signed-in"))),
            Err(SignInError::NotALink("signed-in".into()))
        );
        assert_eq!(
            answer_to(Err(PluginError::Unavailable)),
            Err(SignInError::Plugin(PluginError::Unavailable))
        );
    }

    #[test]
    fn an_answer_to_another_sign_in_is_not_ours() {
        for other in [
            "com.example.app:/signed-in?code=4711&state=y",
            "com.example.app:/signed-in?code=4711",
            "com.example.app:/signed-in?error=access_denied",
            "com.other.app:/signed-in?code=4711&state=x",
            "https://example.com/signed-in?code=4711&state=x",
        ] {
            assert_eq!(
                answer_to(Ok(Some(other))),
                Err(SignInError::NotOurs),
                "{other}"
            );
        }
    }

    #[test]
    fn a_link_without_a_state_needs_none_back() {
        let back = Ok(Some("com.example.app:/signed-in?code=1"));
        assert!(answer_for("https://example.com/authorize", back).is_ok());
    }

    #[test]
    fn a_browser_checks_the_link_that_opens_the_app() {
        let link = |url: &str| url.parse::<Link>().unwrap();
        let back = link("https://example.com/signed-in?code=4711&state=x");
        assert_eq!(BrowserSignIn::check(back.clone(), "x"), Ok(back));
        assert_eq!(
            BrowserSignIn::check(link("https://example.com/signed-in?code=4711&state=y"), "x"),
            Err(SignInError::NotOurs)
        );
        assert_eq!(
            BrowserSignIn::check(
                link(
                    "https://example.com/signed-in?error=access_denied&error_description=No&state=x"
                ),
                "x"
            ),
            Err(SignInError::Refused {
                error: "access_denied".into(),
                description: Some("No".into())
            })
        );
    }
}
