//! A short message that goes away. A browser has no control for it, so this is its own
//! popover with its own button, and the style sheet only says where it is.

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlElement};

use super::{dom, effects::promise, window};

/// A message on the page.
pub struct Shown {
    pub id: u64,
    element: HtmlElement,
    /// As long as Material shows it on Android.
    pub milliseconds: i32,
}

impl Shown {
    /// Gives `None` if the browser is too old for a popover. A screen reader still says the
    /// text then.
    pub fn new(id: u64, text: &str, action: Option<&str>) -> Option<Self> {
        dom::say(text);
        let document = window().document()?;
        let element: HtmlElement = document.create_element("div").ok()?.dyn_into().ok()?;
        element.set_class_name("er-message");
        // It stays when the user clicks somewhere else, and takes no focus.
        element.set_attribute("popover", "manual").ok()?;
        element.set_text_content(Some(text));
        if let Some(action) = action {
            let button = document.create_element("button").ok()?;
            button.set_attribute("type", "button").ok()?;
            button.set_text_content(Some(action));
            element.append_with_str_1(" ").ok()?;
            element.append_child(&button).ok()?;
        }
        document.body()?.append_child(&element).ok()?;
        if element.show_popover().is_err() {
            element.remove();
            return None;
        }
        // The page ends above it, so that it covers nothing.
        let height = format!("{}px", element.offset_height());
        let _ = document
            .body()?
            .style()
            .set_property("--er-message-height", &height);
        Some(Self {
            id,
            element,
            milliseconds: if action.is_some() { 10_000 } else { 4_000 },
        })
    }

    /// The user is about to press its button.
    pub fn is_in_use(&self) -> bool {
        self.element
            .matches(":hover, :focus-within")
            .unwrap_or_default()
    }

    pub fn remove(&self) {
        self.element.remove();
        dom::say("");
    }
}

/// Whether the button belongs to a message.
pub fn has(button: &Element) -> bool {
    button.matches(".er-message > *").unwrap_or_default()
}

pub async fn wait(milliseconds: i32) {
    let timer = promise(|resolve, _| {
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(resolve, milliseconds)
            .expect("a window has timers");
    });
    let _: Result<JsValue, JsValue> = JsFuture::from(timer).await;
}
