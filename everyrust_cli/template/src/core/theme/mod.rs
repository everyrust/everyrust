//! The look of the whole app. Every button follows it.

mod colors;

use everyrust_ui::prelude::*;

pub fn theme() -> Theme {
    Theme::new()
        .accent(colors::ACCENT)
        .buttons(Corners::Rounded)
        // An exception for one platform. There are also `on_ios` and `on_android`.
        .on_web(|theme| theme.buttons(Corners::Round))
}
