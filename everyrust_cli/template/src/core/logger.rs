//! Shows what `log::info!`, `log::warn!` and `log::error!` say: in the console of Xcode, in
//! Logcat, or in the console of the browser.
//!
//! Others can read the log, so never write passwords, tokens or what the user typed into it.

use super::env::env;

/// Call it once, when the app starts.
#[cfg(target_os = "android")]
pub fn start() {
    let config = android_logger::Config::default()
        .with_max_level(env().log_level)
        .with_tag(env!("CARGO_PKG_NAME"));
    android_logger::init_once(config);
}

/// Call it once, when the app starts.
#[cfg(target_arch = "wasm32")]
pub fn start() {
    if let Some(level) = env().log_level.to_level() {
        // It fails only if there is a logger already.
        let _ = console_log::init_with_level(level);
    }
}

/// Call it once, when the app starts.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn start() {
    // It fails only if there is a logger already.
    if log::set_logger(&Console).is_ok() {
        log::set_max_level(env().log_level);
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
struct Console;

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
impl log::Log for Console {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= env().log_level
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}
