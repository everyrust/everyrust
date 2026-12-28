//! What the plugin does in a browser.

use everyrust_ui::plugin::{self, PluginError};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Document, Element, HtmlElement, Window};

use crate::{BrowserSignIn, PageEvent, WebPage};

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

/// An `<iframe>`. The page in it is of another website, so this can't see where the user goes.
pub fn frame(document: &Document) -> Result<Element, JsValue> {
    let frame = document.create_element("iframe")?;
    // The page can't lead the app away, or open a dialog in it. Its links to other tabs work.
    // `update_frame` sets the rest before each page, by its origin.
    frame.set_attribute("sandbox", "allow-scripts")?;
    frame.set_attribute("referrerpolicy", "strict-origin-when-cross-origin")?;
    let style = frame.unchecked_ref::<HtmlElement>().style();
    style.set_property("display", "block")?;
    style.set_property("width", "100%")?;
    style.set_property("border", "0")?;
    let element = frame.clone();
    let loaded = Closure::<dyn Fn()>::new(move || {
        let url = element.get_attribute("src").unwrap_or_default();
        let event = PageEvent::Loaded {
            url,
            title: String::new(),
        };
        plugin::send::<WebPage>(&element, &event);
    });
    frame.add_event_listener_with_callback("load", loaded.as_ref().unchecked_ref())?;
    // The browser frees it together with the frame.
    loaded.into_js_value();
    Ok(frame)
}

pub fn update_frame(page: &WebPage, element: &Element) {
    // Setting the same address again would load the page again.
    if element.get_attribute("data-url").as_ref() != Some(&page.url) {
        let _ = element.set_attribute("data-url", &page.url);
        // A `javascript:` link would run in the page of the app.
        if page.allows(&page.url) {
            // The browser reads the sandbox when the page loads, so it goes first.
            let origin = window().location().origin().unwrap_or_default();
            let sandbox = crate::frame_sandbox(&page.url, &origin);
            let _ = element.set_attribute("sandbox", sandbox);
            let _ = element.set_attribute("src", &page.url);
        } else {
            let _ = element.remove_attribute("src");
            let message = format!("A web page needs an https link, and not {}", page.url);
            web_sys::console::warn_1(&message.into());
        }
    }
    let _ = element.set_attribute("title", &page.label);
    let style = element.unchecked_ref::<HtmlElement>().style();
    let _ = style.set_property("height", &format!("{}px", page.height));
}

/// The page of the app goes to the website, which opens the app again with the link. This
/// does not answer, because the page is gone then.
pub async fn sign_in(sign_in: BrowserSignIn) -> Result<Option<String>, PluginError> {
    let url = web_sys::Url::new(&sign_in.url)?;
    if !matches!(url.protocol().as_str(), "https:" | "http:") {
        return Err(PluginError::Failed(
            "the sign-in needs an https link".into(),
        ));
    }
    window().location().assign(&url.href())?;
    std::future::pending().await
}
