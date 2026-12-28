//! Scans a QR code or a barcode with the camera, in the platform's own scanner, as a plugin of
//! Everyrust.
//!
//! The scanner is a screen of the platform above the app. It closes by itself when it finds a code.
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_scan) says how to add it
//! to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_scan::{Code, Format, ScanCode};
//!
//! enum Event {
//!     Scanned(Result<Option<Code>, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     ScanCode::only([Format::Qr]).request().then_send(Event::Scanned);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(ScanCode::only([Format::Qr])));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Opens the scanner of the platform: `ScanCode::new().request().then_send(Event::Scanned)`.
///
/// The answer is the first code that the camera sees, or `None` if the user closes the scanner. It
/// is
///
/// - [`PluginError::Denied`] if the user did not allow the camera, now or before, and
/// - [`PluginError::Unavailable`] if the device has no scanner: an iPhone older than the XS, an
///   Android phone without Google Play services, or a browser without `BarcodeDetector`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScanCode {
    /// Empty for all of them.
    formats: Vec<Format>,
}

impl ScanCode {
    /// Finds a code of any [`Format`].
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self {
            formats: Vec::new(),
        }
    }

    /// Finds only codes of these formats, such as `ScanCode::only([Format::Qr])`, and doesn't see
    /// the others. It is faster, and the camera doesn't find the barcode next to the QR code by
    /// mistake. With none, it finds all.
    #[must_use]
    pub fn only(formats: impl IntoIterator<Item = Format>) -> Self {
        let mut wanted = Vec::new();
        for format in formats {
            if !wanted.contains(&format) {
                wanted.push(format);
            }
        }
        Self { formats: wanted }
    }

    /// The formats that it finds. Empty for all of them.
    #[must_use]
    pub fn formats(&self) -> &[Format] {
        &self.formats
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Option<Code>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for ScanCode {
    const NAME: &'static str = "everyrust_scan.scan";
    type Output = Option<Code>;

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<Option<Code>, PluginError>> {
        web::scan(self)
    }
}

/// A code that the scanner found.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Code {
    text: String,
    format: Format,
}

impl Code {
    /// For the tests of an app. In the app, a code comes from [`ScanCode`].
    pub fn new(text: impl Into<String>, format: Format) -> Self {
        Self {
            text: text.into(),
            format,
        }
    }

    /// What the code says, such as a link or the number of a product.
    ///
    /// **Anybody can print a code,** so treat it like text that the user typed. To open a screen
    /// with a link in it, parse it as a [`Link`](everyrust_ui::Link).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }
}

/// The kind of a code. iOS, Android and browsers can all read these.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// A QR code, the square one with three corners, such as for a link.
    Qr,
    /// A square with a target in the middle, such as on tickets for trains.
    Aztec,
    /// A small square of dots, such as on medicines and parts.
    DataMatrix,
    /// A wide one of many rows, such as on boarding passes and ID cards.
    Pdf417,
    /// The barcode of most products, with 13 digits. A UPC-A code, the one of products in North
    /// America, is also this, with a 0 first, on every platform.
    Ean13,
    /// The short barcode of small products, with 8 digits.
    Ean8,
    /// The short barcode of small products in North America.
    UpcE,
    /// Letters and digits, such as on parcels.
    Code128,
    /// Letters and digits, such as in factories.
    Code39,
    Code93,
    /// Digits, such as in libraries and blood banks.
    Codabar,
    /// Interleaved 2 of 5, digits, such as on boxes of products (ITF-14).
    Itf,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_read_and_write_these() {
        let all = serde_json::to_string(&ScanCode::new()).unwrap();
        assert_eq!(all, r#"{"formats":[]}"#);
        let some = ScanCode::only([Format::Qr, Format::Ean13, Format::Qr, Format::UpcE]);
        let some = serde_json::to_string(&some).unwrap();
        assert_eq!(some, r#"{"formats":["qr","ean13","upc_e"]}"#);

        let code: Option<Code> =
            serde_json::from_str(r#"{"text":"teashop://teas/mint","format":"qr"}"#).unwrap();
        assert_eq!(code, Some(Code::new("teashop://teas/mint", Format::Qr)));
        let closed: Option<Code> = serde_json::from_str("null").unwrap();
        assert_eq!(closed, None);
    }

    #[test]
    fn each_format_has_the_name_that_swift_and_kotlin_use() {
        let names = [
            (Format::Qr, "qr"),
            (Format::Aztec, "aztec"),
            (Format::DataMatrix, "data_matrix"),
            (Format::Pdf417, "pdf417"),
            (Format::Ean13, "ean13"),
            (Format::Ean8, "ean8"),
            (Format::UpcE, "upc_e"),
            (Format::Code128, "code128"),
            (Format::Code39, "code39"),
            (Format::Code93, "code93"),
            (Format::Codabar, "codabar"),
            (Format::Itf, "itf"),
        ];
        for (format, name) in names {
            assert_eq!(
                serde_json::to_string(&format).unwrap(),
                format!("\"{name}\"")
            );
        }
    }
}
