//! Lets the user pick and take photos, with the platform's own picker and camera, as a plugin of
//! Everyrust.
//!
//! The app gets only the photos that the user picks, so that needs no permission. The camera needs
//! one on iOS. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_photos) says how to add it
//! to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_photos::{Photo, PickPhotos};
//!
//! enum Event {
//!     Picked(Result<Vec<Photo>, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     PickPhotos::up_to(3).request().then_send(Event::Picked);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(PickPhotos::up_to(3)));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use base64::{Engine, prelude::BASE64_STANDARD};
use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Image,
    plugin::{self, Call, PluginError, PluginOperation},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Opens the photo picker of the platform:
/// `PickPhotos::one().request().then_send(Event::Picked)`.
///
/// The answer has the photos in the order in which the user picked them. It is empty if the user
/// closes the picker.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PickPhotos {
    max: u16,
    side: u16,
}

impl PickPhotos {
    #[must_use]
    pub const fn one() -> Self {
        Self::up_to(1)
    }

    /// The user can pick this many, and at least one. Android has a limit of its own, which is
    /// 100 on most phones.
    #[must_use]
    pub const fn up_to(max: u16) -> Self {
        Self {
            max: if max == 0 { 1 } else { max },
            side: 2048,
        }
    }

    /// Makes larger photos smaller, so that the longer side has this many pixels. Without this
    /// it is 2048, which is enough for a whole screen.
    #[must_use]
    pub const fn max_side(mut self, pixels: u16) -> Self {
        self.side = if pixels == 0 { 1 } else { pixels };
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Photo>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PickPhotos {
    const NAME: &'static str = "everyrust_photos.pick";
    type Output = Vec<Photo>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Vec<Photo>, PluginError>> {
        web::pick(self)
    }
}

/// Opens the camera of the platform: `TakePhoto::new().request().then_send(Event::Taken)`.
///
/// The answer is `None` if the user closes the camera. It is
///
/// - [`PluginError::Denied`] if the user did not allow the camera, and
/// - [`PluginError::Unavailable`] if the device has none.
///
/// The photo is only in the app, and not in the photos of the user. In a browser on a computer,
/// the user chooses a file instead.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct TakePhoto {
    side: u16,
}

impl TakePhoto {
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self { side: 2048 }
    }

    /// The same as [`PickPhotos::max_side`].
    #[must_use]
    pub const fn max_side(mut self, pixels: u16) -> Self {
        self.side = if pixels == 0 { 1 } else { pixels };
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Option<Photo>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for TakePhoto {
    const NAME: &'static str = "everyrust_photos.take";
    type Output = Option<Photo>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Option<Photo>, PluginError>> {
        web::take(self)
    }
}

/// A copy of a photo that the user picked or took, as a JPEG file.
///
/// It is upright, and has nothing of what the camera wrote in the photo, such as the place.
///
/// **The copy is gone when the app starts again.** To keep the photo or to send it to a server,
/// [`read`](Self::read) it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    url: String,
    width: u16,
    height: u16,
}

impl Photo {
    /// For the tests of an app. In the app, a photo comes from [`PickPhotos`] or
    /// [`TakePhoto`].
    pub fn new(url: impl Into<String>, width: u16, height: u16) -> Self {
        Self {
            url: url.into(),
            width,
            height,
        }
    }

    /// For [`Image::new`]. It works only in this app, and until the app starts again.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// In pixels.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// In pixels.
    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    /// Shows the whole photo. `label` is what assistive technology reads, and an app can't know
    /// what is on the photo, so say what it is for, such as "Your photo for the card".
    #[must_use]
    pub fn image(&self, label: impl Into<String>) -> Image {
        Image::new(&self.url, label).ratio(self.width, self.height)
    }

    /// Reads the JPEG file: `photo.read().then_send(Event::PhotoRead)`.
    #[must_use]
    pub fn read<Effect, Event>(
        &self,
    ) -> RequestBuilder<
        Effect,
        Event,
        impl Future<Output = Result<Vec<u8>, PluginError>> + use<Effect, Event>,
    >
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        let url = self.url.clone();
        plugin::request(ReadPhoto { url }).map(|file| file.map(|File(bytes)| bytes))
    }
}

/// What [`Photo::read`] asks for. An app needs it only in tests.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadPhoto {
    url: String,
}

impl Call for ReadPhoto {
    const NAME: &'static str = "everyrust_photos.read";
    type Output = File;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<File, PluginError>> {
        web::read(self)
    }
}

/// The bytes of a file, which are base64 in JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File(pub Vec<u8>);

impl Serialize for File {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for File {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        BASE64_STANDARD
            .decode(text)
            .map(Self)
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_read_and_write_these() {
        let pick = serde_json::to_string(&PickPhotos::up_to(3).max_side(800)).unwrap();
        assert_eq!(pick, r#"{"max":3,"side":800}"#);
        let take = serde_json::to_string(&TakePhoto::new().max_side(800)).unwrap();
        assert_eq!(take, r#"{"side":800}"#);
        let photo: Photo =
            serde_json::from_str(r#"{"url":"file:///a.jpg","width":4,"height":3}"#).unwrap();
        assert_eq!(photo, Photo::new("file:///a.jpg", 4, 3));
        let file: File = serde_json::from_str(r#""/9j/""#).unwrap();
        assert_eq!(file, File(vec![0xFF, 0xD8, 0xFF]));
        assert_eq!(serde_json::to_string(&file).unwrap(), r#""/9j/""#);
        // Swift can write a slash like this.
        assert_eq!(serde_json::from_str::<File>(r#""\/9j\/""#).unwrap(), file);
    }
}
