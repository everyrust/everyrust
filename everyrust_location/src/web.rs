//! What the plugin does in a browser, with the Geolocation API.
//!
//! The types of `web-sys` for it are unstable, so it has its own.

use everyrust_ui::plugin::PluginError;
use js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;

use crate::{CurrentLocation, Location};

#[wasm_bindgen]
extern "C" {
    type Geolocation;

    #[wasm_bindgen(method, catch, js_name = getCurrentPosition)]
    fn get_current_position(
        this: &Geolocation,
        done: &Function,
        fail: &Function,
        options: &Object,
    ) -> Result<(), JsValue>;
}

/// The codes of `GeolocationPositionError`.
const DENIED: u16 = 1;
const UNAVAILABLE: u16 = 2;
const TIMEOUT: u16 = 3;

#[allow(clippy::future_not_send)] // A browser has one thread.
pub async fn current(wanted: CurrentLocation) -> Result<Location, PluginError> {
    let geolocation = geolocation()?;
    let options = Object::new();
    set(&options, "enableHighAccuracy", &wanted.precise.into())?;
    // One from a moment ago is as good, and faster.
    set(&options, "maximumAge", &10_000.into())?;
    set(&options, "timeout", &30_000.into())?;
    let mut failed = None;
    let found = Promise::new(&mut |done, fail| {
        // The browser asks the user first, if it has not yet.
        failed = geolocation
            .get_current_position(&done, &fail, &options)
            .err();
    });
    if let Some(error) = failed {
        return Err(error.into());
    }
    let position = JsFuture::from(found).await.map_err(problem)?;
    location(&position, wanted.precise)
}

/// Unavailable in a page that is not `https`, or a browser without it.
fn geolocation() -> Result<Geolocation, PluginError> {
    let window = web_sys::window().expect("the UI runs in a page");
    if !window.is_secure_context() {
        return Err(PluginError::Unavailable);
    }
    let geolocation = Reflect::get(&window.navigator(), &"geolocation".into())?;
    if geolocation.is_object() {
        Ok(geolocation.unchecked_into())
    } else {
        Err(PluginError::Unavailable)
    }
}

/// A browser does not let the user choose an approximate location, so it is what the app asked
/// for.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A time is a whole number.
fn location(position: &JsValue, precise: bool) -> Result<Location, PluginError> {
    let coordinates = Reflect::get(position, &"coords".into())?;
    let number = |of: &JsValue, name: &str| -> Result<f64, PluginError> {
        Reflect::get(of, &name.into())?
            .as_f64()
            .ok_or_else(|| PluginError::Failed(format!("the location has no {name}")))
    };
    Ok(Location {
        latitude: number(&coordinates, "latitude")?,
        longitude: number(&coordinates, "longitude")?,
        accuracy: number(&coordinates, "accuracy")?,
        time: number(position, "timestamp")? as u64,
        precise,
    })
}

fn set(object: &Object, name: &str, value: &JsValue) -> Result<(), PluginError> {
    Reflect::set(object, &name.into(), value)?;
    Ok(())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A code is a small number.
fn problem(error: JsValue) -> PluginError {
    let code = Reflect::get(&error, &"code".into())
        .ok()
        .and_then(|code| code.as_f64());
    match code.map(|code| code as u16) {
        Some(DENIED) => PluginError::Denied,
        // Such as when the location services of the computer are off.
        Some(UNAVAILABLE) => PluginError::Unavailable,
        Some(TIMEOUT) => PluginError::Failed("the location was not found in time".into()),
        _ => error.into(),
    }
}
