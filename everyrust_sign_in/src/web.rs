//! What the plugin does in a browser. The buttons come from the scripts of Apple and Google.

use everyrust_ui::plugin::{self, NativeView, PluginError};
use js_sys::{Array, Function, JSON, Object, Promise, Reflect};
use serde::Serialize;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{CustomEvent, Document, DomException, Element, HtmlScriptElement, Window};

use crate::{
    AppleAccount, AppleButton, GoogleAccount, GoogleButton,
    button::{Label, Outcome},
};

const GOOGLE: &str = "https://accounts.google.com/gsi/client";
const APPLE: &str =
    "https://appleid.cdn-apple.com/appleauth/static/jsapi/appleid/1/en_US/appleid.auth.js";

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

fn document() -> Document {
    window().document().expect("a window has a page")
}

/// `get(window, "a.b")` is `window.a.b`, or `undefined` if a part of it is not there.
fn get(object: &JsValue, path: &str) -> JsValue {
    path.split('.').fold(object.clone(), |object, name| {
        Reflect::get(&object, &name.into()).unwrap_or(JsValue::UNDEFINED)
    })
}

fn text(object: &JsValue, path: &str) -> Option<String> {
    get(object, path)
        .as_string()
        .filter(|text| !text.is_empty())
}

/// Calls `object.name(...)`.
fn call(object: &JsValue, name: &str, arguments: &[JsValue]) -> Result<JsValue, JsValue> {
    let function: Function = get(object, name)
        .dyn_into()
        .map_err(|_| JsValue::from_str(&format!("the browser has no {name}")))?;
    function.apply(object, &arguments.iter().collect::<Array>())
}

fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let object = Object::new();
    for (name, value) in fields {
        let _ = Reflect::set(&object, &(*name).into(), value);
    }
    object.into()
}

/// Adds a script to the page, if it is not there yet, and waits until `global` is there.
async fn load(url: &str, global: &str) -> Result<JsValue, JsValue> {
    let window = window();
    if get(&window, global).is_undefined() {
        let selector = format!("script[src='{url}']");
        let script = if let Some(script) = document().query_selector(&selector)? {
            script
        } else {
            let script: HtmlScriptElement = document().create_element("script")?.unchecked_into();
            script.set_src(url);
            script.set_async(true);
            document()
                .body()
                .expect("the UI is in it")
                .append_child(&script)?;
            script.into()
        };
        let loaded = Promise::new(&mut |done, failed| {
            let _ = script.add_event_listener_with_callback("load", &done);
            let _ = script.add_event_listener_with_callback("error", &failed);
        });
        if JsFuture::from(loaded).await.is_err() {
            // So that the next button tries again.
            script.remove();
            return Err(JsValue::from_str("the button could not be loaded"));
        }
    }
    Ok(get(&window, global))
}

/// Draws the button only if it is not the same one. The buttons of Apple and Google can't change.
fn is_new(view: &impl Serialize, element: &Element) -> bool {
    let now = serde_json::to_string(view).unwrap_or_default();
    let name = JsValue::from_str("everyrustButton");
    if get(element, "everyrustButton").as_string().as_ref() == Some(&now) {
        return false;
    }
    let _ = Reflect::set(element, &name, &now.into());
    true
}

fn is_dark() -> bool {
    let query = window().match_media("(prefers-color-scheme: dark)");
    query.ok().flatten().is_some_and(|query| query.matches())
}

fn failed<Account>(error: &JsValue) -> Outcome<Account> {
    let text = match PluginError::from(error.clone()) {
        PluginError::Failed(text) => text,
        error => error.to_string(),
    };
    Outcome {
        account: None,
        error: Some(text),
    }
}

/// The browser frees it together with what holds it.
fn callback(run: impl Fn(JsValue) + 'static) -> JsValue {
    Closure::<dyn Fn(JsValue)>::new(run).into_js_value()
}

pub fn google_button(button: &GoogleButton, element: &Element) {
    if !is_new(button, element) {
        return;
    }
    let (button, element) = (button.clone(), element.clone());
    spawn_local(async move {
        if let Err(error) = draw_google(&button, &element).await {
            plugin::send::<GoogleButton>(&element, &failed(&error));
        }
    });
}

async fn draw_google(button: &GoogleButton, element: &Element) -> Result<(), JsValue> {
    let google = load(GOOGLE, "google.accounts.id").await?;
    let target = element.clone();
    let done = callback(move |response| {
        let outcome = Outcome {
            account: text(&response, "credential").map(|id_token| GoogleAccount { id_token }),
            error: Some("Google gave no token".into()),
        };
        plugin::send::<GoogleButton>(&target, &outcome);
    });
    let options = object(&[
        ("client_id", (&button.client_id).into()),
        ("nonce", (&button.nonce).into()),
        ("callback", done),
    ]);
    call(&google, "initialize", &[options])?;
    let label = match button.label {
        Label::SignIn => "signin_with",
        Label::SignUp => "signup_with",
        Label::Continue => "continue_with",
    };
    let theme = if is_dark() { "filled_black" } else { "outline" };
    let look = object(&[("text", label.into()), ("theme", theme.into())]);
    element.set_inner_html("");
    call(&google, "renderButton", &[element.into(), look])?;
    Ok(())
}

pub fn sign_out_of_google() -> Result<(), PluginError> {
    let google = get(&window(), "google.accounts.id");
    // Without the script there was no sign-in.
    if !google.is_undefined() {
        call(&google, "disableAutoSelect", &[])?;
    }
    Ok(())
}

pub fn apple_button(button: &AppleButton, element: &Element) {
    if !is_new(button, element) {
        return;
    }
    let (button, element) = (button.clone(), element.clone());
    spawn_local(async move {
        if let Err(error) = draw_apple(&button, &element).await {
            plugin::send::<AppleButton>(&element, &failed(&error));
        }
    });
}

async fn draw_apple(button: &AppleButton, element: &Element) -> Result<(), JsValue> {
    let Some(web) = &button.web else {
        return Ok(());
    };
    let apple = load(APPLE, "AppleID.auth").await?;
    let look = [
        // Apple's script looks for this id.
        ("id", "appleid-signin"),
        (
            "data-type",
            match button.label {
                Label::SignIn => "sign-in",
                Label::SignUp => "sign-up",
                Label::Continue => "continue",
            },
        ),
        ("data-color", if is_dark() { "white" } else { "black" }),
        ("style", "width: 15rem; height: 2.75rem; cursor: pointer"),
    ];
    let place = document().create_element("div")?;
    for (name, value) in look {
        place.set_attribute(name, value)?;
    }
    element.replace_children_with_node_1(&place);
    let options = object(&[
        ("clientId", (&web.services_id).into()),
        ("scope", "name email".into()),
        ("redirectURI", (&web.redirect_url).into()),
        ("nonce", (&button.nonce).into()),
        ("usePopup", true.into()),
    ]);
    call(&apple, "init", &[options])?;
    listen_to_apple()
}

/// Apple's script says it to the whole page. Listens once, and tells the button that is there.
fn listen_to_apple() -> Result<(), JsValue> {
    let page = document();
    if get(&page, "everyrustApple").is_truthy() {
        return Ok(());
    }
    Reflect::set(&page, &"everyrustApple".into(), &true.into())?;
    let done = callback(|event| {
        let detail = event.unchecked_into::<CustomEvent>().detail();
        tell_apple(&apple_account(&detail));
    });
    page.add_event_listener_with_callback("AppleIDSignInOnSuccess", done.unchecked_ref())?;
    let done = callback(|event| {
        let detail = event.unchecked_into::<CustomEvent>().detail();
        let error = text(&detail, "error").unwrap_or_else(|| "Apple gave no reason".into());
        let is_closed = ["popup_closed_by_user", "user_cancelled_authorize"];
        if !is_closed.contains(&error.as_str()) {
            tell_apple(&Outcome {
                account: None,
                error: Some(error),
            });
        }
    });
    page.add_event_listener_with_callback("AppleIDSignInOnFailure", done.unchecked_ref())
}

fn tell_apple(outcome: &<AppleButton as NativeView>::Event) {
    let place = document().get_element_by_id("appleid-signin");
    if let Some(element) = place.and_then(|place| place.parent_element()) {
        plugin::send::<AppleButton>(&element, outcome);
    }
}

fn apple_account(detail: &JsValue) -> Outcome<AppleAccount> {
    let name = [
        text(detail, "user.name.firstName"),
        text(detail, "user.name.lastName"),
    ];
    let name = name.into_iter().flatten().collect::<Vec<_>>().join(" ");
    let account = text(detail, "authorization.id_token")
        .zip(text(detail, "authorization.code"))
        .map(|(id_token, code)| AppleAccount {
            id_token,
            code,
            name: Some(name).filter(|name| !name.is_empty()),
            email: text(detail, "user.email"),
        });
    Outcome {
        account,
        error: Some("Apple gave no token".into()),
    }
}

pub async fn create_passkey(options: String) -> Result<Option<String>, PluginError> {
    passkey(&options, "parseCreationOptionsFromJSON", "create").await
}

pub async fn use_passkey(options: String) -> Result<Option<String>, PluginError> {
    passkey(&options, "parseRequestOptionsFromJSON", "get").await
}

async fn passkey(options: &str, parse: &str, ask: &str) -> Result<Option<String>, PluginError> {
    let keys = get(&window(), "PublicKeyCredential");
    // It is not there in a page without `https`, or in an old browser.
    if get(&keys, parse).is_undefined() {
        return Err(PluginError::Unavailable);
    }
    let options = call(&keys, parse, &[JSON::parse(options)?])?;
    let options = object(&[("publicKey", options)]);
    let asked = call(&get(&window(), "navigator.credentials"), ask, &[options])?;
    match JsFuture::from(asked.unchecked_into::<Promise>()).await {
        Ok(key) => {
            let answer = JSON::stringify(&call(&key, "toJSON", &[])?)?;
            Ok(Some(answer.into()))
        }
        // Closed by the user. Browsers say the same if there is no passkey, to tell nobody.
        Err(error) if is_named(&error, "NotAllowedError") => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn is_named(error: &JsValue, name: &str) -> bool {
    let error = error.dyn_ref::<DomException>();
    error.is_some_and(|error| error.name() == name)
}
