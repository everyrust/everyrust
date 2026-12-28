//! Lets the user pick photos and videos, and take photos, with the platform's own picker and
//! camera, as a plugin of Everyrust.
//!
//! The app gets only the photos and videos that the user picks, so that needs no permission. The
//! camera needs one on iOS. The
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

use std::{future::Future, time::Duration};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Image, Video,
    plugin::{self, Bytes, Call, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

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

/// Opens the photo picker of the platform with only videos:
/// `PickVideos::one().request().then_send(Event::Picked)`.
///
/// The answer has the videos in the order in which the user picked them. It is empty if the user
/// closes the picker.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PickVideos {
    max: u16,
}

impl PickVideos {
    #[must_use]
    pub const fn one() -> Self {
        Self::up_to(1)
    }

    /// The same as [`PickPhotos::up_to`].
    #[must_use]
    pub const fn up_to(max: u16) -> Self {
        Self {
            max: if max == 0 { 1 } else { max },
        }
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<VideoFile>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PickVideos {
    const NAME: &'static str = "everyrust_photos.pick_videos";
    type Output = Vec<VideoFile>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Vec<VideoFile>, PluginError>> {
        web::pick_videos(self)
    }
}

/// Opens the photo picker of the platform with photos and videos:
/// `PickMedia::up_to(5).request().then_send(Event::Picked)`.
///
/// The answer has them in the order in which the user picked them. It is empty if the user closes
/// the picker.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PickMedia {
    max: u16,
    side: u16,
}

impl PickMedia {
    #[must_use]
    pub const fn one() -> Self {
        Self::up_to(1)
    }

    /// The same as [`PickPhotos::up_to`].
    #[must_use]
    pub const fn up_to(max: u16) -> Self {
        let photos = PickPhotos::up_to(max);
        Self {
            max: photos.max,
            side: photos.side,
        }
    }

    /// The same as [`PickPhotos::max_side`], for the photos.
    #[must_use]
    pub const fn max_side(mut self, pixels: u16) -> Self {
        self.side = if pixels == 0 { 1 } else { pixels };
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Media>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PickMedia {
    const NAME: &'static str = "everyrust_photos.pick_media";
    type Output = Vec<Media>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Vec<Media>, PluginError>> {
        web::pick_media(self)
    }
}

/// A photo or a video, from [`PickMedia`].
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Media {
    Photo(Photo),
    Video(VideoFile),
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
        plugin::request(ReadPhoto { url }).map(|file| file.map(|Bytes(bytes)| bytes))
    }
}

/// A video that the user picked, as a file that the platform can play.
///
/// It is the whole file, and not a smaller copy. On iOS and Android it is a copy in the app, and in
/// a browser the file of the user.
///
/// **The copy is gone when the app starts again.** To keep the video or to send it to a server,
/// [`read`](Self::read) it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct VideoFile {
    url: String,
    width: u16,
    height: u16,
    /// In milliseconds.
    duration: u64,
}

impl VideoFile {
    /// For the tests of an app. In the app, a video comes from [`PickVideos`] or [`PickMedia`].
    pub fn new(url: impl Into<String>, width: u16, height: u16, duration: Duration) -> Self {
        Self {
            url: url.into(),
            width,
            height,
            duration: u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
        }
    }

    /// For [`Video::new`]. It works only in this app, and until the app starts again.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// In pixels, as it is shown: a video that was taken upright is higher than wide. It is 0 if
    /// a browser can't play the video.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// In pixels, and 0 if a browser can't play the video.
    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    /// How long it plays. It is 0 if a browser can't play the video.
    #[must_use]
    pub const fn duration(&self) -> Duration {
        Duration::from_millis(self.duration)
    }

    /// Plays the video in the player of the platform, with its shape. `label` is what assistive
    /// technology reads, such as "Your video for the card".
    #[must_use]
    pub fn player(&self, label: impl Into<String>) -> Video {
        let video = Video::new(&self.url, label);
        if self.width > 0 && self.height > 0 {
            video.ratio(self.width, self.height)
        } else {
            video
        }
    }

    /// Reads the whole file: `video.read().then_send(Event::VideoRead)`.
    ///
    /// All its bytes are in the memory at once, and a minute of video can have 100 MB, so look at
    /// the [`duration`](Self::duration) first.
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

/// What [`Photo::read`] and [`VideoFile::read`] ask for. An app needs it only in tests.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadPhoto {
    url: String,
}

impl Call for ReadPhoto {
    const NAME: &'static str = "everyrust_photos.read";
    type Output = Bytes;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Bytes, PluginError>> {
        web::read(self)
    }
}

#[cfg(test)]
mod tests {
    use everyrust_core::Command;
    use everyrust_ui::{Node, UiEffect};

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

        let pick = serde_json::to_string(&PickVideos::up_to(0)).unwrap();
        assert_eq!(pick, r#"{"max":1}"#);
        let pick = serde_json::to_string(&PickMedia::up_to(5).max_side(800)).unwrap();
        assert_eq!(pick, r#"{"max":5,"side":800}"#);
        let media: Vec<Media> = serde_json::from_str(
            r#"[{"photo":{"url":"file:///a.jpg","width":4,"height":3}},
                {"video":{"url":"file:///b.mov","width":1080,"height":1920,"duration":2500}}]"#,
        )
        .unwrap();
        let video = VideoFile::new("file:///b.mov", 1080, 1920, Duration::from_millis(2500));
        let photo = Photo::new("file:///a.jpg", 4, 3);
        assert_eq!(media, [Media::Photo(photo), Media::Video(video)]);
    }

    #[test]
    fn a_video_plays_with_its_shape() {
        let widget = |video: Video| Node::<()>::from(video).widget().clone();
        let video = VideoFile::new("file:///b.mov", 1080, 1920, Duration::from_secs(3));
        assert_eq!(video.duration(), Duration::from_secs(3));
        assert_eq!(
            widget(video.player("Card")),
            widget(Video::new("file:///b.mov", "Card").ratio(1080, 1920))
        );
        // A browser that can't play it doesn't know its shape.
        let unknown = VideoFile::new("blob:1", 0, 0, Duration::ZERO);
        assert_eq!(
            widget(unknown.player("Card")),
            widget(Video::new("blob:1", "Card"))
        );
    }

    #[test]
    fn a_video_is_read_like_a_photo() {
        let video = VideoFile::new("file:///b.mov", 4, 3, Duration::ZERO);
        let mut command: Command<UiEffect, Result<Vec<u8>, PluginError>> =
            video.read().then_send(|bytes| bytes);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let read = ReadPhoto {
            url: "file:///b.mov".into(),
        };
        assert_eq!(request.operation.read(), Some(read));
    }
}
