//! What differs between the builds of the app, from the folder `env`. A build has only its own
//! file in it.
//!
//! These files are part of the app, so everyone who has the app can read them. Secrets belong
//! on your server.

mod flavor;

use std::sync::LazyLock;

use log::LevelFilter;
use serde::Deserialize;

pub use flavor::Flavor;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Env {
    /// The server of the app, without a `/` at the end. iOS and Android allow only `https`.
    pub api_url: String,
    /// The least important messages that are in the log.
    pub log_level: LevelFilter,
}

impl Env {
    /// # Errors
    ///
    /// Fails if the file has something missing, unknown or wrong. The tests read all of them, so
    /// this never happens to a user.
    pub fn read(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

/// The values of this build.
pub fn env() -> &'static Env {
    static ENV: LazyLock<Env> =
        LazyLock::new(|| Env::read(FILE).expect("the file in `env` is valid"));
    &ENV
}

const FILE: &str = match Flavor::CURRENT {
    Flavor::Debug => include_str!("../../../env/debug.json"),
    Flavor::Profile => include_str!("../../../env/profile.json"),
    Flavor::Production => include_str!("../../../env/production.json"),
};
