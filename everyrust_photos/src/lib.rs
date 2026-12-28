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

use std::{future::Future, path::PathBuf, time::Duration};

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
/// [`read`](Self::read) it, or, if it is large, read it from its [`path`](Self::path).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct VideoFile {
    url: String,
    width: u16,
    height: u16,
    /// In milliseconds.
    duration: u64,
    /// In bytes.
    size: u64,
}

impl VideoFile {
    /// For the tests of an app. In the app, a video comes from [`PickVideos`] or [`PickMedia`].
    /// `size` is in bytes.
    pub fn new(
        url: impl Into<String>,
        width: u16,
        height: u16,
        duration: Duration,
        size: u64,
    ) -> Self {
        Self {
            url: url.into(),
            width,
            height,
            duration: u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
            size,
        }
    }

    /// For [`Video::new`]. It works only in this app, and until the app starts again.
    ///
    /// It is a `file:` URL on iOS and Android, and a `blob:` URL in a browser.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Where the copy is on iOS and Android, to read it a part at a time with [`std::fs::File`],
    /// such as to send it to a server in parts. It is `None` in a browser, which has no paths.
    #[must_use]
    pub fn path(&self) -> Option<PathBuf> {
        let path = self.url.strip_prefix("file://")?;
        let mut bytes = Vec::with_capacity(path.len());
        let mut rest = path.as_bytes();
        // The URL encodes some characters, such as a space as `%20`.
        while let Some((&byte, after)) = rest.split_first() {
            let hex = after
                .get(..2)
                .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit));
            let hex = hex.and_then(|hex| std::str::from_utf8(hex).ok());
            match hex.map(|hex| u8::from_str_radix(hex, 16)) {
                Some(Ok(decoded)) if byte == b'%' => {
                    bytes.push(decoded);
                    rest = &after[2..];
                }
                _ => {
                    bytes.push(byte);
                    rest = after;
                }
            }
        }
        String::from_utf8(bytes).ok().map(PathBuf::from)
    }

    /// In bytes, to decide whether to [`read`](Self::read) it.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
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
    /// the [`size`](Self::size) first. For a larger one, use the [`path`](Self::path).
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
                {"video":{"url":"file:///b.mov","width":1080,"height":1920,"duration":2500,
                 "size":9000}}]"#,
        )
        .unwrap();
        let video = VideoFile::new(
            "file:///b.mov",
            1080,
            1920,
            Duration::from_millis(2500),
            9000,
        );
        let photo = Photo::new("file:///a.jpg", 4, 3);
        assert_eq!(media, [Media::Photo(photo), Media::Video(video)]);
    }

    #[test]
    fn a_video_plays_with_its_shape() {
        let widget = |video: Video| Node::<()>::from(video).widget().clone();
        let video = VideoFile::new("file:///b.mov", 1080, 1920, Duration::from_secs(3), 0);
        assert_eq!(video.duration(), Duration::from_secs(3));
        assert_eq!(
            widget(video.player("Card")),
            widget(Video::new("file:///b.mov", "Card").ratio(1080, 1920))
        );
        // A browser that can't play it doesn't know its shape.
        let unknown = VideoFile::new("blob:1", 0, 0, Duration::ZERO, 0);
        assert_eq!(
            widget(unknown.player("Card")),
            widget(Video::new("blob:1", "Card"))
        );
    }

    #[test]
    fn a_video_is_read_like_a_photo() {
        let video = VideoFile::new("file:///b.mov", 4, 3, Duration::ZERO, 0);
        let mut command: Command<UiEffect, Result<Vec<u8>, PluginError>> =
            video.read().then_send(|bytes| bytes);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let read = ReadPhoto {
            url: "file:///b.mov".into(),
        };
        assert_eq!(request.operation.read(), Some(read));
    }

    #[test]
    fn a_large_video_is_read_from_its_path() {
        let video = |url| VideoFile::new(url, 4, 3, Duration::ZERO, 0);
        let copy = video("file:///var/My%20App/Caches/b.mov");
        assert_eq!(copy.path(), Some(PathBuf::from("/var/My App/Caches/b.mov")));
        assert_eq!(
            video("file:///a/100%").path(),
            Some(PathBuf::from("/a/100%"))
        );
        assert_eq!(video("blob:https://shop.example/1").path(), None);
    }
}
