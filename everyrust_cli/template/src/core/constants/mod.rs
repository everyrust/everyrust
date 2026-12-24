//! Fixed values. Secrets don't belong here, because everyone who has the app can read them.

pub mod storage_keys;

use log::LevelFilter;

/// The server of the app. iOS and Android allow only `https`.
pub const API_URL: &str = "https://api.example.com";

/// The least important messages that are in the log. All builds for a phone are optimised, so
/// the app can't tell by itself if you are developing.
pub const LOG_LEVEL: LevelFilter = LevelFilter::Info;
