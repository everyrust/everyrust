//! What the plugin does in a browser.

use everyrust_ui::plugin::{Bytes, PluginError};
use js_sys::{Array, Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Document, File, HtmlAnchorElement, HtmlInputElement, Response, Url, Window};

use crate::{PickFiles, PickedFile, ReadFile, SaveFile};

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

fn document() -> Document {
    window().document().expect("a window has a page")
}

pub async fn pick(pick: PickFiles) -> Result<Vec<PickedFile>, PluginError> {
    let input: HtmlInputElement = document().create_element("input")?.unchecked_into();
    input.set_type("file");
    input.set_accept(&pick.types.join(","));
    input.set_multiple(pick.several);
    let closed = Promise::new(&mut |done, _| {
        let done = Closure::once_into_js(move || done.call0(&JsValue::NULL));
        for event in ["change", "cancel"] {
            let _ = input.add_event_listener_with_callback(event, done.unchecked_ref());
        }
    });
    input.click();
    JsFuture::from(closed).await?;
    let files = input.files().map_or_else(Array::new, |f| Array::from(&f));
    files.iter().map(|file| picked(&file.into())).collect()
}

/// The browser keeps the file as it is now, so this needs no copy.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A size is a whole number.
fn picked(file: &File) -> Result<PickedFile, PluginError> {
    let url = Url::create_object_url_with_blob(file)?;
    let kind = Some(file.type_()).filter(|kind| !kind.is_empty());
    Ok(PickedFile {
        kind,
        ..PickedFile::new(url, file.name(), file.size() as u64)
    })
}

pub async fn read(file: ReadFile) -> Result<Bytes, PluginError> {
    let file = JsFuture::from(window().fetch_with_str(&file.url)).await?;
    let bytes = JsFuture::from(file.unchecked_into::<Response>().array_buffer()?).await?;
    Ok(Bytes(Uint8Array::new(&bytes).to_vec()))
}

pub fn save(file: &SaveFile) -> Result<bool, PluginError> {
    let bytes = Uint8Array::from(file.bytes.0.as_slice());
    let blob = Blob::new_with_u8_array_sequence(&Array::of1(&bytes))?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = document().create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download(&file.name);
    link.click();
    // Some browsers read it only after this, so it can't be freed right away.
    let free = Closure::once_into_js(move || Url::revoke_object_url(&url));
    window().set_timeout_with_callback_and_timeout_and_arguments_0(free.unchecked_ref(), 60_000)?;
    Ok(true)
}
