//! What the plugin does in a browser.
//!
//! Browsers have no scanner with a live camera, and we don't draw one. A file field with `capture`
//! opens the camera of a phone, as for a photo, and `BarcodeDetector` reads the code in the photo.
//! The types of `web-sys` for it are unstable, so it has its own.

use everyrust_ui::plugin::PluginError;
use js_sys::{Array, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;
use web_sys::{File, HtmlInputElement, ImageBitmap, Window};

use crate::{Code, Format, ScanCode};

#[wasm_bindgen]
extern "C" {
    type BarcodeDetector;

    #[wasm_bindgen(constructor, catch)]
    fn new(options: &Object) -> Result<BarcodeDetector, JsValue>;

    #[wasm_bindgen(static_method_of = BarcodeDetector, js_name = getSupportedFormats, catch)]
    fn supported_formats() -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn detect(this: &BarcodeDetector, image: &ImageBitmap) -> Result<Promise, JsValue>;
}

const ALL: [Format; 12] = [
    Format::Qr,
    Format::Aztec,
    Format::DataMatrix,
    Format::Pdf417,
    Format::Ean13,
    Format::Ean8,
    Format::UpcE,
    Format::Code128,
    Format::Code39,
    Format::Code93,
    Format::Codabar,
    Format::Itf,
];

/// The names in `BarcodeDetector`. UPC-A is an EAN-13 code, as on iOS.
const fn names(format: Format) -> &'static [&'static str] {
    match format {
        Format::Qr => &["qr_code"],
        Format::Aztec => &["aztec"],
        Format::DataMatrix => &["data_matrix"],
        Format::Pdf417 => &["pdf417"],
        Format::Ean13 => &["ean_13", "upc_a"],
        Format::Ean8 => &["ean_8"],
        Format::UpcE => &["upc_e"],
        Format::Code128 => &["code_128"],
        Format::Code39 => &["code_39"],
        Format::Code93 => &["code_93"],
        Format::Codabar => &["codabar"],
        Format::Itf => &["itf"],
    }
}

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

#[allow(clippy::future_not_send)] // A browser has one thread.
pub async fn scan(wanted: ScanCode) -> Result<Option<Code>, PluginError> {
    // Chromium on Android, macOS and ChromeOS has it. Safari, Firefox, and Chromium on Windows and
    // Linux don't.
    if !Reflect::has(&window(), &"BarcodeDetector".into())? {
        return Err(PluginError::Unavailable);
    }
    let supported = JsFuture::from(BarcodeDetector::supported_formats()?).await?;
    let supported: Vec<String> = Array::from(&supported)
        .iter()
        .filter_map(|name| name.as_string())
        .collect();
    let wanted = if wanted.formats.is_empty() {
        &ALL[..]
    } else {
        &wanted.formats[..]
    };
    let formats: Array = wanted
        .iter()
        .flat_map(|format| names(*format))
        .filter(|name| supported.iter().any(|supported| supported == *name))
        .map(|name| JsValue::from_str(name))
        .collect();
    if formats.length() == 0 {
        return Err(PluginError::Unavailable);
    }

    let Some(photo) = take().await? else {
        return Ok(None);
    };
    let options = Object::new();
    Reflect::set(&options, &"formats".into(), &formats)?;
    let detector = BarcodeDetector::new(&options)?;
    let image = JsFuture::from(window().create_image_bitmap_with_blob(&photo)?)
        .await
        .map_err(|_| PluginError::Failed("the browser can't read this photo".into()))?;
    let image: ImageBitmap = image.unchecked_into();
    let found = JsFuture::from(detector.detect(&image)?).await;
    image.close();
    let found = Array::from(&found?);
    found
        .iter()
        .find_map(|barcode| code(&barcode))
        .map(Some)
        .ok_or_else(|| PluginError::Failed("the photo has no code that can be read".into()))
}

/// A `DetectedBarcode`, if it is one of ours.
fn code(barcode: &JsValue) -> Option<Code> {
    let field = |name: &str| Reflect::get(barcode, &name.into()).ok()?.as_string();
    let (text, name) = (field("rawValue")?, field("format")?);
    if name == "upc_a" {
        return Some(Code::new(format!("0{text}"), Format::Ean13));
    }
    let format = ALL.into_iter().find(|format| names(*format)[0] == name)?;
    Some(Code::new(text, format))
}

/// The photo that the user takes. A phone opens its camera for it, and a computer lets the user
/// choose a file.
#[allow(clippy::future_not_send)]
async fn take() -> Result<Option<File>, JsValue> {
    let document = window().document().expect("a window has a page");
    let input: HtmlInputElement = document.create_element("input")?.unchecked_into();
    input.set_type("file");
    input.set_accept("image/*");
    // The camera on the back. A browser on a computer ignores this.
    input.set_attribute("capture", "environment")?;
    let closed = Promise::new(&mut |done, _| {
        let done = Closure::once_into_js(move || done.call0(&JsValue::NULL));
        for event in ["change", "cancel"] {
            let _ = input.add_event_listener_with_callback(event, done.unchecked_ref());
        }
    });
    input.click();
    JsFuture::from(closed).await?;
    Ok(input.files().and_then(|files| files.get(0)))
}
