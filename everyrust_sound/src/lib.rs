//! Plays and records sound, with the platform's own player and recorder, as a plugin of
//! Everyrust.
//!
//! - [`SoundPlayer`] is the player of the platform in a screen, with its own buttons.
//! - [`PlaySound`] plays a short sound without a player, such as for a sound effect.
//! - [`RecordSound`] and [`StopRecording`] record from the microphone, and give a [`Recording`].
//!
//! Recording needs a permission, which the platform asks for the first time. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_sound) says how to add it to
//! an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_sound::{RecordSound, Recording, StopRecording};
//!
//! enum Event {
//!     Started(Result<(), PluginError>),
//!     Stopped(Result<Option<Recording>, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     RecordSound::new().request().then_send(Event::Started);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(RecordSound::new()));
//!
//! let mut command: Command<UiEffect, Event> =
//!     StopRecording::new().request().then_send(Event::Stopped);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(StopRecording::new()));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::{future::Future, path::PathBuf, time::Duration};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::{
    Node,
    plugin::{self, Bytes, Call, NativeView, PluginError, PluginOperation},
};
use serde::{Deserialize, Serialize};

/// The player of the platform, with its own buttons: `SoundPlayer::new(url, title).into()`.
///
/// | | iOS | Android | Browser |
/// | --- | --- | --- | --- |
/// | Shows | `AVPlayerViewController` | `MiniController` of Media3, with Material 3 | `<audio controls>` |
/// | The title | Read by `VoiceOver` | In the player, and read by `TalkBack` | Read by screen readers |
///
/// It starts when the user presses play, and stops other apps' music while it plays. It stops when
/// the app leaves the screen. The app doesn't know how far it is.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SoundPlayer {
    url: String,
    title: String,
}

impl SoundPlayer {
    /// `url` is an `https` URL of a file that every platform can play, such as AAC in an M4A file
    /// or MP3, or the URL of a [`Recording`] or of a file that the user picked. `title` says what it
    /// is, such as "Your message for the card". Android shows it, and assistive technology reads
    /// it.
    pub fn new(url: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            title: title.into(),
        }
    }
}

/// No event can come from the player.
#[derive(Serialize, Deserialize)]
pub enum NoEvent {}

impl NativeView for SoundPlayer {
    const NAME: &'static str = "everyrust_sound.player";
    type Event = NoEvent;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        web::create_player(document)
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::update_player(self, element);
    }
}

impl<Event> From<SoundPlayer> for Node<Event> {
    fn from(player: SoundPlayer) -> Self {
        plugin::node(&player, |never| match never {})
    }
}

/// Plays a short sound without a player, such as when something is done:
/// `PlaySound::url(url).request().then_send(Event::Played)`.
///
/// The answer comes when it has played to the end. It is for a few seconds of sound, because it
/// can't be stopped, and the whole file is read first.
///
/// - **With other sound:** it plays along with the music of other apps, and doesn't stop it.
/// - **Silent:** it is quiet when the iPhone is set to silent, and on Android when the phone is
///   silent, as the sounds of the system are. A browser plays it anyway.
/// - **In a browser,** it plays only after the user pressed something on the page.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PlaySound {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    bytes: Option<Bytes>,
}

impl PlaySound {
    /// The sound of this URL: an `https` URL, or the URL of a [`Recording`] or of a file that the
    /// user picked.
    pub fn url(url: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            bytes: None,
        }
    }

    /// A sound in the app, with `include_bytes!("../assets/done.m4a")`. The bytes go to the
    /// platform each time it plays, so keep it small. AAC in an M4A file, MP3 and WAV play
    /// everywhere.
    pub fn bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            url: None,
            bytes: Some(Bytes(bytes.into())),
        }
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PlaySound {
    const NAME: &'static str = "everyrust_sound.play";
    type Output = ();

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<(), PluginError>> {
        web::play(self)
    }
}

/// Starts to record from the microphone: `RecordSound::new().request().then_send(Event::Started)`.
///
/// The answer comes when it records. [`StopRecording`] stops it and gives the file. The platform
/// shows that the microphone is on, such as a dot at the top of the screen. It is
///
/// - [`PluginError::Denied`] if the user did not allow the microphone, now or before,
/// - [`PluginError::Unavailable`] if there is no microphone, or a browser can't record, and
/// - [`PluginError::Failed`] if it records already.
///
/// While it records, other apps' music is quiet. Stop it when the app goes to the background,
/// because then the platforms give it no more sound.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RecordSound {}

impl RecordSound {
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self {}
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for RecordSound {
    const NAME: &'static str = "everyrust_sound.record";
    type Output = ();

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<(), PluginError>> {
        web::record()
    }
}

/// Stops the recording of [`RecordSound`]:
/// `StopRecording::new().request().then_send(Event::Stopped)`.
///
/// The answer is the [`Recording`], or `None` if nothing was recording, such as after the app
/// started again.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct StopRecording {}

impl StopRecording {
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self {}
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Option<Recording>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for StopRecording {
    const NAME: &'static str = "everyrust_sound.stop";
    type Output = Option<Recording>;

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<Option<Recording>, PluginError>> {
        web::stop()
    }
}

/// A file of sound from the microphone, from [`StopRecording`].
///
/// It is AAC in an M4A file on iOS and Android, and in a browser what the browser records:
/// M4A in Safari and Chrome, and Opus in a `WebM` or Ogg file in Firefox and older browsers.
/// [`kind`](Self::kind) says which.
///
/// **The file is gone when the app starts again.** To keep it or to send it to a server,
/// [`read`](Self::read) it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    url: String,
    /// In milliseconds.
    duration: u64,
    /// In bytes.
    size: u64,
    #[serde(rename = "type")]
    kind: String,
}

impl Recording {
    /// For the tests of an app. In the app, a recording comes from [`StopRecording`]. `size` is in
    /// bytes, and `kind` is a type such as `audio/mp4`.
    pub fn new(
        url: impl Into<String>,
        duration: Duration,
        size: u64,
        kind: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            duration: u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
            size,
            kind: kind.into(),
        }
    }

    /// For [`SoundPlayer::new`] and [`PlaySound::url`]. It works only in this app, and until the
    /// app starts again.
    ///
    /// It is a `file:` URL on iOS and Android, and a `blob:` URL in a browser.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Where the file is on iOS and Android, to read it a part at a time with [`std::fs::File`].
    /// It is `None` in a browser, which has no paths.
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

    /// How long it plays.
    #[must_use]
    pub const fn duration(&self) -> Duration {
        Duration::from_millis(self.duration)
    }

    /// In bytes. A minute is about 0.5 MB on iOS and Android.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// The type of the file: `audio/mp4` for M4A, or `audio/webm` or `audio/ogg` in some
    /// browsers. Give it to a server with the file.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Plays it in the player of the platform. `title` says what it is, such as "Your message".
    #[must_use]
    pub fn player(&self, title: impl Into<String>) -> SoundPlayer {
        SoundPlayer::new(&self.url, title)
    }

    /// Reads the whole file: `recording.read().then_send(Event::RecordingRead)`.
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
        plugin::request(ReadRecording { url }).map(|file| file.map(|Bytes(bytes)| bytes))
    }
}

/// What [`Recording::read`] asks for. An app needs it only in tests.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadRecording {
    url: String,
}

impl Call for ReadRecording {
    const NAME: &'static str = "everyrust_sound.read";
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

    #[test]
    fn swift_and_kotlin_read_and_write_these() {
        let play = serde_json::to_string(&PlaySound::url("https://a.example/done.m4a")).unwrap();
        assert_eq!(play, r#"{"url":"https://a.example/done.m4a"}"#);
        let play = serde_json::to_string(&PlaySound::bytes(*b"\xFF\xF1")).unwrap();
        assert_eq!(play, r#"{"bytes":"//E="}"#);
        assert_eq!(serde_json::to_string(&RecordSound::new()).unwrap(), "{}");
        assert_eq!(serde_json::to_string(&StopRecording::new()).unwrap(), "{}");

        let recording: Option<Recording> = serde_json::from_str(
            r#"{"url":"file:///a.m4a","duration":2500,"size":9000,"type":"audio/mp4"}"#,
        )
        .unwrap();
        let expected = Recording::new(
            "file:///a.m4a",
            Duration::from_millis(2500),
            9000,
            "audio/mp4",
        );
        assert_eq!(recording, Some(expected));
        // Nothing was recording.
        assert_eq!(
            serde_json::from_str::<Option<Recording>>("null").unwrap(),
            None
        );
    }

    #[test]
    fn the_player_is_a_view_of_the_plugin() {
        let recording = Recording::new("file:///a.m4a", Duration::ZERO, 0, "audio/mp4");
        let node: Node<()> = recording.player("Your message").into();
        let Widget::Plugin { name, input, .. } = node.widget() else {
            panic!("a player is a plugin");
        };
        assert_eq!(name, "everyrust_sound.player");
        let input: Value = serde_json::from_str(input).unwrap();
        assert_eq!(
            input,
            json!({ "url": "file:///a.m4a", "title": "Your message" })
        );
    }

    #[test]
    fn a_recording_is_read_and_played_by_its_url() {
        let recording = Recording::new("blob:1", Duration::from_secs(3), 0, "audio/webm");
        assert_eq!(recording.duration(), Duration::from_secs(3));
        assert_eq!(recording.kind(), "audio/webm");
        let mut command: Command<UiEffect, Result<Vec<u8>, PluginError>> =
            recording.read().then_send(|bytes| bytes);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let read = ReadRecording {
            url: "blob:1".into(),
        };
        assert_eq!(request.operation.read(), Some(read));
        assert_eq!(recording.path(), None);
        let copy = Recording::new("file:///var/My%20App/a.m4a", Duration::ZERO, 0, "audio/mp4");
        assert_eq!(copy.path(), Some(PathBuf::from("/var/My App/a.m4a")));
    }
}
