//! What the plugin does in a browser.

use everyrust_ui::plugin::{self, PluginError};
use js_sys::Reflect;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Clipboard, Document, DomException, Element, Navigator, ShareData, Url, Window};

use crate::{CopyText, OpenLink, OpenSettings, PasteButton, Share};

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

/// Whether the browser has this. It leaves some things out, also if the page is not `https`.
fn has(navigator: &Navigator, name: &str) -> bool {
    Reflect::get(navigator, &name.into()).is_ok_and(|value| !value.is_undefined())
}

fn clipboard() -> Result<Clipboard, PluginError> {
    let navigator = window().navigator();
    if has(&navigator, "clipboard") {
        Ok(navigator.clipboard())
    } else {
        Err(PluginError::Unavailable)
    }
}

fn is_named(error: &JsValue, name: &str) -> bool {
    let error = error.dyn_ref::<DomException>();
    error.is_some_and(|error| error.name() == name)
}

pub async fn share(share: Share) -> Result<(), PluginError> {
    let navigator = window().navigator();
    if !has(&navigator, "share") {
        return Err(PluginError::Unavailable);
    }
    let data = ShareData::new();
    if let Some(text) = &share.text {
        data.set_text(text);
    }
    if let Some(link) = &share.link {
        data.set_url(link);
    }
    match JsFuture::from(navigator.share_with_data(&data)).await {
        // The user closed it.
        Err(error) if !is_named(&error, "AbortError") => Err(error.into()),
        _ => Ok(()),
    }
}

pub async fn copy(copy: CopyText) -> Result<(), PluginError> {
    JsFuture::from(clipboard()?.write_text(&copy.text)).await?;
    Ok(())
}

pub async fn open(link: OpenLink) -> Result<(), PluginError> {
    // The browser's own reading, so that nothing can hide the start of the link.
    let url = Url::new(&link.url)?;
    let result = match url.protocol().as_str() {
        // These would run or show something as a part of this page.
        "javascript:" | "data:" | "blob:" | "file:" | "vbscript:" => {
            return Err(PluginError::Unavailable);
        }
        "http:" | "https:" => window()
            .open_with_url_and_target_and_features(&url.href(), "_blank", "noopener")
            .map(drop),
        // An app opens these, and the page stays.
        _ => window().location().set_href(&url.href()),
    };
    result.map_err(Into::into)
}

pub async fn settings(_: OpenSettings) -> Result<(), PluginError> {
    Err(PluginError::Unavailable)
}

pub fn paste_button(document: &Document) -> Result<Element, JsValue> {
    let button = document.create_element("button")?;
    button.set_attribute("type", "button")?;
    button.set_class_name("er-button");
    let element = button.clone();
    let pressed = Closure::<dyn Fn()>::new(move || {
        let element = element.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(clipboard) = clipboard() else { return };
            // It fails if the user doesn't allow it.
            let text = JsFuture::from(clipboard.read_text()).await;
            let text = text.ok().and_then(|text| text.as_string());
            if let Some(text) = text.filter(|text| !text.is_empty()) {
                plugin::send::<PasteButton>(&element, &text);
            }
        });
    });
    button.add_event_listener_with_callback("click", pressed.as_ref().unchecked_ref())?;
    // The browser frees it together with the button.
    pressed.into_js_value();
    Ok(button)
}
