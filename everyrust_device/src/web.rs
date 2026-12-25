//! What the plugin does in a browser.

use everyrust_ui::plugin::PluginError;
use js_sys::Reflect;
use web_sys::Navigator;

use crate::{Device, Haptic, Platform};

fn navigator() -> Navigator {
    let window = web_sys::window().expect("the UI runs in a page");
    window.navigator()
}

pub fn device() -> Device {
    let languages = navigator().languages();
    Device {
        languages: languages
            .iter()
            .filter_map(|language| language.as_string())
            .collect(),
        ..Device::new(Platform::Web)
    }
}

/// A browser knows only times, in milliseconds.
pub fn play(haptic: Haptic) -> Result<(), PluginError> {
    let navigator = navigator();
    // Safari and Firefox don't have it.
    if !Reflect::has(&navigator, &"vibrate".into())? {
        return Err(PluginError::Unavailable);
    }
    match haptic {
        Haptic::Success => navigator.vibrate_with_duration(20),
        Haptic::Error => {
            let twice = [30, 60, 30].map(js_sys::Number::from);
            navigator.vibrate_with_pattern(&twice.iter().collect::<js_sys::Array>())
        }
        Haptic::Selection => navigator.vibrate_with_duration(5),
        Haptic::Tap => navigator.vibrate_with_duration(10),
    };
    Ok(())
}
