//! A browser can ask for the face, the finger or the screen lock only with a passkey. So this keeps
//! one for the website, which no server knows.

use everyrust_ui::plugin::PluginError;
use js_sys::{Array, Function, JSON, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{DomException, Storage, Window};

use crate::Lock;

/// The id of the passkey is here. It starts with `?` if the last try did not work.
const KEY: &str = "everyrust_unlock";

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

fn storage() -> Result<Storage, PluginError> {
    window().local_storage()?.ok_or(PluginError::Unavailable)
}

/// `get(window, "a.b")` is `window.a.b`, or `undefined` if a part of it is not there.
fn get(object: &JsValue, path: &str) -> JsValue {
    path.split('.').fold(object.clone(), |object, name| {
        Reflect::get(&object, &name.into()).unwrap_or(JsValue::UNDEFINED)
    })
}

/// Calls `object.name(...)`. An old browser, or a page without `https`, does not have it.
fn call(object: &JsValue, name: &str, arguments: &[JsValue]) -> Result<JsValue, PluginError> {
    let function: Function = get(object, name)
        .dyn_into()
        .map_err(|_| PluginError::Unavailable)?;
    Ok(function.apply(object, &arguments.iter().collect::<Array>())?)
}

pub async fn lock() -> Result<Lock, PluginError> {
    let keys = get(&window(), "PublicKeyCredential");
    let asked = call(&keys, "isUserVerifyingPlatformAuthenticatorAvailable", &[])?;
    let is_there = JsFuture::from(asked.unchecked_into::<Promise>()).await?;
    if is_there.is_truthy() {
        Ok(Lock::ScreenLock)
    } else {
        Err(PluginError::Unavailable)
    }
}

pub async fn unlock() -> Result<bool, PluginError> {
    lock().await?;
    let storage = storage()?;
    let Some(kept) = storage.get_item(KEY)? else {
        let Some(key) = ask("parseCreationOptionsFromJSON", "create", &creation()).await? else {
            return Ok(false);
        };
        let id = get(&key, "id").as_string().unwrap_or_default();
        storage.set_item(KEY, &id)?;
        return is_user(&call(&get(&key, "response"), "getAuthenticatorData", &[])?);
    };
    let id = kept.trim_start_matches('?');
    if let Some(key) = ask("parseRequestOptionsFromJSON", "get", &request(id)).await? {
        storage.set_item(KEY, id)?;
        return is_user(&get(&key, "response.authenticatorData"));
    }
    // A browser says the same if the user closed it, and if the passkey is gone. So after two times,
    // the next one makes a new passkey, or nobody could ever unlock it again.
    if kept.starts_with('?') {
        storage.remove_item(KEY)?;
    } else {
        storage.set_item(KEY, &format!("?{id}"))?;
    }
    Ok(false)
}

/// Shows the screen of the browser. The answer is `None` if the user closes it.
async fn ask(parse: &str, ask: &str, options: &str) -> Result<Option<JsValue>, PluginError> {
    let window = window();
    let keys = get(&window, "PublicKeyCredential");
    let parsed = call(&keys, parse, &[JSON::parse(options)?])?;
    let options = Object::new();
    Reflect::set(&options, &"publicKey".into(), &parsed)?;
    let asked = call(
        &get(&window, "navigator.credentials"),
        ask,
        &[options.into()],
    )?;
    match JsFuture::from(asked.unchecked_into::<Promise>()).await {
        Ok(key) => Ok(Some(key)),
        Err(error) if is_closed(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn is_closed(error: &JsValue) -> bool {
    let error = error.dyn_ref::<DomException>();
    error.is_some_and(|error| error.name() == "NotAllowedError")
}

/// One bit says that the device checked who it is, and not only that somebody touched it.
fn is_user(data: &JsValue) -> Result<bool, PluginError> {
    const FLAGS: u32 = 32;
    const USER_VERIFIED: u8 = 0b100;
    let data = data.is_object().then(|| Uint8Array::new(data));
    let data = data.ok_or(PluginError::Unavailable)?;
    Ok(data.length() > FLAGS && data.get_index(FLAGS) & USER_VERIFIED != 0)
}

// Nobody checks the signature, so the challenge is always the same.

/// The user is always the same too, so that a new passkey takes the place of the old one.
fn creation() -> String {
    let title = window().document().map(|page| page.title());
    let name = title.filter(|title| !title.is_empty());
    let name = JsValue::from_str(name.as_deref().unwrap_or("Unlock"));
    let name = JSON::stringify(&name).map_or_else(|_| r#""Unlock""#.into(), String::from);
    format!(
        r#"{{"rp":{{"name":{name}}},
        "user":{{"id":"ZXZlcnlydXN0X3VubG9jaw","name":{name},"displayName":{name}}},
        "challenge":"ZXZlcnlydXN0X3VubG9jaw",
        "pubKeyCredParams":[{{"type":"public-key","alg":-7}},{{"type":"public-key","alg":-257}}],
        "authenticatorSelection":{{"authenticatorAttachment":"platform",
        "residentKey":"preferred","userVerification":"required"}}}}"#
    )
}

fn request(id: &str) -> String {
    format!(
        r#"{{"challenge":"ZXZlcnlydXN0X3VubG9jaw","userVerification":"required",
        "allowCredentials":[{{"type":"public-key","id":"{id}","transports":["internal"]}}]}}"#
    )
}
