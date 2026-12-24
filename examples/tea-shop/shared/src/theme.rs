//! The look of the whole app. Every button follows it.

use everyrust_ui::prelude::*;

pub fn theme() -> Theme {
    Theme::new()
        .accent(Color::hex(0x2F6B4F))
        .buttons(Corners::Rounded)
        // An exception for one platform. There are also `on_ios` and `on_android`.
        .on_web(|theme| theme.buttons(Corners::Round))
}
