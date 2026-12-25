//! Lets the user open and save files, with the platform's own screens, as a plugin of Everyrust.
//!
//! The app gets only the files that the user picks, and saves only where the user says, so it
//! needs no permission. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_files) says how to add it
//! to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_files::{PickFiles, PickedFile, SaveFile};
//!
//! enum Event {
//!     Picked(Result<Vec<PickedFile>, PluginError>),
//!     Saved(Result<bool, PluginError>),
//! }
//!
//! let pick = PickFiles::one().only(["application/pdf"]);
//! let mut command: Command<UiEffect, Event> = pick.clone().request().then_send(Event::Picked);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(pick));
//!
//! let save = SaveFile::new("teas.csv", "mint,6.00");
//! let mut command: Command<UiEffect, Event> = save.clone().request().then_send(Event::Saved);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(save));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Bytes, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Opens the screen of the platform where the user picks files, also from services such as
/// iCloud Drive and Google Drive: `PickFiles::one().request().then_send(Event::Picked)`.
///
/// The answer is empty if the user closes the screen.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PickFiles {
    several: bool,
    types: Vec<String>,
}

impl PickFiles {
    #[must_use]
    pub const fn one() -> Self {
        Self {
            several: false,
            types: Vec::new(),
        }
    }

    /// The user can pick as many as they like. No platform has a limit for this.
    #[must_use]
    pub const fn several() -> Self {
        Self {
            several: true,
            types: Vec::new(),
        }
    }

    /// Only files of these types, such as `application/pdf`, `text/csv` or `image/*`.
    ///
    /// It helps the user to find the right file, but the app still has to check what is in it:
    /// the platforms look only at the end of the name, and some let the user pick other files.
    #[must_use]
    pub fn only<T: Into<String>>(mut self, types: impl IntoIterator<Item = T>) -> Self {
        self.types = types.into_iter().map(Into::into).collect();
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<PickedFile>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PickFiles {
    const NAME: &'static str = "everyrust_files.pick";
    type Output = Vec<PickedFile>;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Vec<PickedFile>, PluginError>> {
        web::pick(self)
    }
}

/// A copy of a file that the user picked.
///
/// **The copy is gone when the app starts again.** To keep it, [`read`](Self::read) it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PickedFile {
    url: String,
    name: String,
    size: u64,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl PickedFile {
    /// For the tests of an app. In the app, a file comes from [`PickFiles`].
    pub fn new(url: impl Into<String>, name: impl Into<String>, size: u64) -> Self {
        Self {
            url: url.into(),
            name: name.into(),
            size,
            kind: None,
        }
    }

    /// The name that the user sees, such as `teas.csv`. Show it, but don't use it as a path.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// In bytes. Look at it before you [`read`](Self::read) the file, which needs that much memory
    /// and more.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// Such as `text/csv`, if the platform knows it.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// Where the copy is. It works only in this app, and until the app starts again.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Reads the whole file: `file.read().then_send(Event::FileRead)`.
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
        plugin::request(ReadFile { url }).map(|file| file.map(|Bytes(bytes)| bytes))
    }
}

/// What [`PickedFile::read`] asks for. An app needs it only in tests.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReadFile {
    url: String,
}

impl Call for ReadFile {
    const NAME: &'static str = "everyrust_files.read";
    type Output = Bytes;

    #[cfg(target_arch = "wasm32")]
    fn run(self) -> impl Future<Output = Result<Bytes, PluginError>> {
        web::read(self)
    }
}

/// Opens the screen of the platform where the user says where to save a file:
/// `SaveFile::new("teas.csv", text).request().then_send(Event::Saved)`.
///
/// The answer is `true`, or `false` if the user closes the screen. A browser downloads the file
/// and does not say what became of it, so the answer there is always `true`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SaveFile {
    name: String,
    bytes: Bytes,
}

impl SaveFile {
    /// `name` is what the screen suggests, and the user can change it. Its end, such as `.csv`,
    /// says what type of file it is. What a file name can't have, such as `/`, becomes `_`.
    pub fn new(name: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        let name: String = name.into();
        let is_bad = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
        let name = name.replace(is_bad, "_");
        // A file that starts with a dot is hidden.
        let name = name.trim().trim_start_matches('.');
        Self {
            name: if name.is_empty() { "file" } else { name }.into(),
            bytes: Bytes(bytes.into()),
        }
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<bool, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for SaveFile {
    const NAME: &'static str = "everyrust_files.save";
    type Output = bool;

    #[cfg(target_arch = "wasm32")]
    async fn run(self) -> Result<bool, PluginError> {
        web::save(&self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_and_kotlin_read_and_write_these() {
        let pick = PickFiles::several().only(["image/*"]);
        let pick = serde_json::to_string(&pick).unwrap();
        assert_eq!(pick, r#"{"several":true,"types":["image/*"]}"#);
        let save = serde_json::to_string(&SaveFile::new("a.txt", "Hi!")).unwrap();
        assert_eq!(save, r#"{"name":"a.txt","bytes":"SGkh"}"#);
        // Swift leaves out what is not there.
        let file = r#"{"url":"file:///1","name":"a.txt","size":3}"#;
        let file: PickedFile = serde_json::from_str(file).unwrap();
        assert_eq!(file, PickedFile::new("file:///1", "a.txt", 3));
    }

    #[test]
    fn a_name_is_never_a_path() {
        let name = |name: &str| SaveFile::new(name, "").name;
        assert_eq!(name("Teas 2026.csv"), "Teas 2026.csv");
        assert_eq!(name("../../a:b.csv"), "_.._a_b.csv");
        assert_eq!(name(" .. "), "file");
    }
}
