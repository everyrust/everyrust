//! The live picture of the camera inside a screen of the app, and a photo from it, as a plugin of
//! Everyrust: `AVFoundation` on iOS, `CameraX` on Android, and `getUserMedia` in a browser.
//!
//! The [`Camera`] is a view, which takes its place in the layout like a map. The app draws its own
//! buttons next to it, with the widgets that it has, and [`Capture`] takes a photo from it. For
//! a photo in the camera of the platform, full screen, use `everyrust_photos` instead.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_camera) says how to add
//! it to an app.
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_camera::{Camera, CameraEvent, Capture, Photo};
//!
//! enum Event {
//!     Camera(CameraEvent),
//!     ShutterPressed,
//!     Captured(Result<Photo, PluginError>),
//! }
//!
//! // In `view`:
//! let camera: Node<Event> = Camera::new("Your tea leaves").on_event(Event::Camera);
//! let shutter = Button::new("Take photo", Event::ShutterPressed);
//!
//! // In `update`, for `Event::ShutterPressed`:
//! let mut command: Command<UiEffect, Event> = Capture::new().request().then_send(Event::Captured);
//! # let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! # assert_eq!(request.operation.read(), Some(Capture::new()));
//! ```

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Image, Node,
    plugin::{self, Bytes, Call, NativeView, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

/// Which camera of the device.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    /// The one on the back, which looks away from the user.
    #[default]
    Back,
    /// The one above the screen, which looks at the user.
    Front,
}

/// The live picture of a camera, in the layout of a screen: `Camera::new(label).on_event(...)`.
///
/// | | iOS | Android | Browser |
/// | --- | --- | --- | --- |
/// | Shows | `AVCaptureVideoPreviewLayer` | `CameraXViewfinder` of `CameraX` | A `<video>` with `getUserMedia` |
/// | Asks the user | The first time it is shown | When it is shown, until the user says "Don't ask again" | When it is shown, as the browser decides |
///
/// The camera is on while the view is on the screen and the app is in the foreground, and off
/// otherwise. It asks for the camera when it is shown, because the user opened this screen for
/// it. The picture fills the view, so its edges can be cut off. Only one camera can be on at a
/// time, so show one of these at a time.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    label: String,
    facing: Facing,
    width: u16,
    height: u16,
}

impl Camera {
    /// The camera on the back. `label` says what the camera is for, for assistive technology,
    /// such as "Your tea leaves".
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            facing: Facing::Back,
            width: 3,
            height: 4,
        }
    }

    /// Which camera it shows. When it changes, the view turns to the other camera.
    #[must_use]
    pub const fn facing(mut self, facing: Facing) -> Self {
        self.facing = facing;
        self
    }

    /// The shape of the view, which takes all the free width. The default is `ratio(3, 4)`, the
    /// shape of a photo of a phone that is held upright.
    ///
    /// # Panics
    ///
    /// Panics if a number is 0.
    #[must_use]
    pub const fn ratio(mut self, width: u16, height: u16) -> Self {
        assert!(
            width > 0 && height > 0,
            "a camera needs a width and a height"
        );
        self.width = width;
        self.height = height;
        self
    }

    /// The view, which says with a [`CameraEvent`] when the picture is there, or why it is not.
    pub fn on_event<Event>(
        self,
        on_event: impl Fn(CameraEvent) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        plugin::node(&self, on_event)
    }
}

impl NativeView for Camera {
    const NAME: &'static str = "everyrust_camera.camera";
    type Event = CameraEvent;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        web::create(document)
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::update(self, element);
    }
}

/// What happened to the [`Camera`].
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CameraEvent {
    /// The picture is there, and [`Capture`] can take a photo. It comes again after the camera
    /// was off, such as when the app comes back from the background, and after a change of
    /// [`Facing`].
    Started,
    /// The user did not allow the camera, now or before. The view shows nothing. Say what the
    /// camera is for, and offer `OpenSettings` of `everyrust_share`.
    Denied,
    /// The device has no such camera, such as the iOS Simulator, or a computer without one, or it
    /// can't be used now, such as because another app has it. The view shows nothing.
    Unavailable,
}

/// Takes a photo from the [`Camera`] that is on the screen:
/// `Capture::new().request().then_send(Event::Captured)`.
///
/// The answer is
///
/// - [`PluginError::Denied`] if the user did not allow the camera, and
/// - [`PluginError::Failed`] if no camera is on, such as before [`CameraEvent::Started`].
///
/// The photo is the whole picture of the camera, so it can show more at its edges than the view.
/// It is only in the app, and not in the photos of the user.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    side: u16,
}

impl Capture {
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self { side: 2048 }
    }

    /// Makes the photo smaller, so that the longer side has this many pixels. Without this it is
    /// 2048, which is enough for a whole screen.
    #[must_use]
    pub const fn max_side(mut self, pixels: u16) -> Self {
        self.side = if pixels == 0 { 1 } else { pixels };
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Photo, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for Capture {
    const NAME: &'static str = "everyrust_camera.capture";
    type Output = Photo;

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<Photo, PluginError>> {
        web::capture(self)
    }
}

/// A photo from [`Capture`], as a JPEG file.
///
/// It is upright, and has nothing of what the camera wrote in the photo, such as the place.
///
/// **The file is gone when the app starts again.** To keep the photo or to send it to a server,
/// [`read`](Self::read) it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    url: String,
    width: u16,
    height: u16,
}

impl Photo {
    /// For the tests of an app. In the app, a photo comes from [`Capture`].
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

    /// Shows the whole photo. `label` is what assistive technology reads, such as "Your photo of
    /// the tea leaves".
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
        plugin::request(ReadPhoto { url }).map(|file| file.map(|Bytes(bytes)| bytes))
    }
}

/// What [`Photo::read`] asks for. An app needs it only in tests.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadPhoto {
    url: String,
}

impl Call for ReadPhoto {
    const NAME: &'static str = "everyrust_camera.read";
    type Output = Bytes;

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<Bytes, PluginError>> {
        web::read(self)
    }
}

#[cfg(test)]
mod tests {
    use everyrust_core::Command;
    use everyrust_ui::{UiEffect, Widget};
    use serde_json::{Value, json};

    use super::*;

    fn input(node: &Node<()>) -> Value {
        let Widget::Plugin { name, input, .. } = node.widget() else {
            panic!("a camera is a plugin");
        };
        assert_eq!(name, "everyrust_camera.camera");
        serde_json::from_str(input).unwrap()
    }

    #[test]
    fn swift_and_kotlin_get_these() {
        let node = Camera::new("Leaves").on_event(|_| ());
        let expected = json!({ "label": "Leaves", "facing": "back", "width": 3, "height": 4 });
        assert_eq!(input(&node), expected);

        let node = Camera::new("You")
            .facing(Facing::Front)
            .ratio(16, 9)
            .on_event(|_| ());
        let expected = json!({ "label": "You", "facing": "front", "width": 16, "height": 9 });
        assert_eq!(input(&node), expected);

        let capture = serde_json::to_string(&Capture::new().max_side(0)).unwrap();
        assert_eq!(capture, r#"{"side":1}"#);
        assert_eq!(
            serde_json::to_string(&Capture::new()).unwrap(),
            r#"{"side":2048}"#
        );
    }

    #[test]
    fn swift_and_kotlin_send_these() {
        let events: Vec<CameraEvent> =
            serde_json::from_str(r#"["started","denied","unavailable"]"#).unwrap();
        let expected = [
            CameraEvent::Started,
            CameraEvent::Denied,
            CameraEvent::Unavailable,
        ];
        assert_eq!(events, expected);
        let photo: Photo =
            serde_json::from_str(r#"{"url":"file:///a.jpg","width":3,"height":4}"#).unwrap();
        assert_eq!(photo, Photo::new("file:///a.jpg", 3, 4));
    }

    #[test]
    fn a_photo_is_read_from_its_file() {
        let photo = Photo::new("file:///a.jpg", 3, 4);
        let mut command: Command<UiEffect, Result<Vec<u8>, PluginError>> =
            photo.read().then_send(|bytes| bytes);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let read = ReadPhoto {
            url: "file:///a.jpg".into(),
        };
        assert_eq!(request.operation.read(), Some(read));
    }

    #[test]
    fn a_photo_shows_with_its_shape() {
        let widget = |image: Image| Node::<()>::from(image).widget().clone();
        let photo = Photo::new("file:///a.jpg", 3, 4);
        assert_eq!(
            widget(photo.image("Leaves")),
            widget(Image::new("file:///a.jpg", "Leaves").ratio(3, 4))
        );
    }

    #[test]
    #[should_panic(expected = "a camera needs a width and a height")]
    fn a_camera_has_a_shape() {
        let _ = Camera::new("Leaves").ratio(0, 1);
    }
}
