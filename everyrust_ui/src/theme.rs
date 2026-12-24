use serde::Serialize;

/// The look of the whole app, in one place.
///
/// What you don't set stays as the platform has it. A platform can have exceptions:
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # let theme =
/// Theme::new()
///     .accent(Color::hex(0x3A56C5))
///     .buttons(Corners::Square)
///     .on_web(|theme| theme.buttons(Corners::Round))
/// # ;
/// ```
///
/// Give it to [`export_app!`](crate::export_app).
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Theme {
    pub(crate) accent: Option<Accent>,
    pub(crate) buttons: Corners,
}

/// The corners of buttons.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Corners {
    /// What the platform uses.
    #[default]
    Platform,
    Square,
    /// A little round.
    Rounded,
    /// As round as possible.
    Round,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Platform {
    Ios,
    Android,
    Web,
    /// For example a test on a computer.
    Other,
}

const PLATFORM: Platform = if cfg!(target_os = "ios") {
    Platform::Ios
} else if cfg!(target_os = "android") {
    Platform::Android
} else if cfg!(target_arch = "wasm32") {
    Platform::Web
} else {
    Platform::Other
};

impl Theme {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The color of primary buttons, and of what the user can press or has chosen.
    ///
    /// Primary buttons have exactly this color. Where it is the color of text, it gets
    /// darker or lighter if people couldn't read it otherwise.
    #[must_use]
    pub fn accent(mut self, color: Color) -> Self {
        self.accent = Some(Accent::new(color));
        self
    }

    /// The corners of all buttons that have a shape.
    #[must_use]
    pub const fn buttons(mut self, corners: Corners) -> Self {
        self.buttons = corners;
        self
    }

    /// Change the theme only on iOS.
    #[must_use]
    pub fn on_ios(self, change: impl FnOnce(Self) -> Self) -> Self {
        self.on(Platform::Ios, change)
    }

    /// Change the theme only on Android.
    #[must_use]
    pub fn on_android(self, change: impl FnOnce(Self) -> Self) -> Self {
        self.on(Platform::Android, change)
    }

    /// Change the theme only in a browser.
    #[must_use]
    pub fn on_web(self, change: impl FnOnce(Self) -> Self) -> Self {
        self.on(Platform::Web, change)
    }

    fn on(self, platform: Platform, change: impl FnOnce(Self) -> Self) -> Self {
        if PLATFORM == platform {
            change(self)
        } else {
            self
        }
    }
}

/// A color, such as `Color::hex(0x3A56C5)`.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(transparent)]
pub struct Color(u32);

impl Color {
    const WHITE: Self = Self(0xFF_FFFF);
    const BLACK: Self = Self(0);

    /// The number that design tools show after `#`, with six digits.
    ///
    /// # Panics
    ///
    /// Panics if the number has more than six digits.
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        assert!(rgb <= 0xFF_FFFF, "a color has six digits, such as 0x3A56C5");
        Self(rgb)
    }

    /// The color as a style sheet has it.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn css(self) -> String {
        format!("#{:06x}", self.0)
    }

    fn channels(self) -> [f64; 3] {
        let [_, red, green, blue] = self.0.to_be_bytes();
        [red, green, blue].map(f64::from)
    }

    /// `amount` is from 0 to 1.
    fn mix(self, other: Self, amount: f64) -> Self {
        let mut others = other.channels().into_iter();
        let [red, green, blue] = self.channels().map(|channel| {
            let other = others.next().unwrap_or_default();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mixed = (other - channel).mul_add(amount, channel).round() as u8;
            mixed
        });
        Self(u32::from_be_bytes([0, red, green, blue]))
    }

    /// The contrast as the web's accessibility guidelines (WCAG) define it, from 1 to 21.
    fn contrast(self, other: Self) -> f64 {
        let luminance = |color: Self| {
            let [red, green, blue] = color.channels().map(|channel| {
                let channel = channel / 255.0;
                if channel <= 0.040_45 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            });
            0.0722f64.mul_add(blue, 0.2126f64.mul_add(red, 0.7152 * green))
        };
        let (a, b) = (luminance(self), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Move to `end` until text in this color can be read on `background`.
    fn readable_on(self, background: Self, end: Self) -> Self {
        (0..=20)
            .map(|step| self.mix(end, f64::from(step) / 20.0))
            .find(|color| color.contrast(background) >= READABLE)
            .unwrap_or(end)
    }
}

/// The lowest contrast for normal text in the guidelines.
const READABLE: f64 = 4.5;

/// The accent color for each use, so that all renderers have the same.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Accent {
    /// Behind the label of a primary button.
    pub fill: Color,
    pub on_fill: Color,
    /// Text in light mode.
    pub light: Color,
    /// Text in dark mode.
    pub dark: Color,
}

impl Accent {
    /// The darkest background in light mode, and the lightest in dark mode.
    const LIGHT: Color = Color(0xF2_F2F7);
    const DARK: Color = Color(0x1F_1F23);

    fn new(fill: Color) -> Self {
        let on_fill = if fill.contrast(Color::WHITE) >= READABLE {
            Color::WHITE
        } else {
            Color::BLACK
        };
        Self {
            fill,
            on_fill,
            light: fill.readable_on(Self::LIGHT, Color::BLACK),
            dark: fill.readable_on(Self::DARK, Color::WHITE),
        }
    }
}

#[cfg(test)]
// Colours are easier to read without separators.
#[allow(clippy::unreadable_literal)]
mod tests {
    use super::*;

    #[test]
    fn text_can_be_read_with_any_accent() {
        for color in [
            0x3A56C5, 0xFFD400, 0x000000, 0xFFFFFF, 0x808080, 0xFF0000, 0x00FF00, 0x0000FF,
        ] {
            let accent = Accent::new(Color::hex(color));
            assert_eq!(accent.fill, Color::hex(color));
            for (text, background) in [
                (accent.on_fill, accent.fill),
                (accent.light, Accent::LIGHT),
                (accent.dark, Accent::DARK),
            ] {
                assert!(text.contrast(background) >= READABLE, "{color:06x}");
            }
        }
    }

    #[test]
    fn a_color_that_can_be_read_does_not_change() {
        let blue = Accent::new(Color::hex(0x3A56C5));
        assert_eq!(blue.light, blue.fill);
        assert_ne!(blue.dark, blue.fill);
    }

    #[test]
    fn only_the_exceptions_of_this_platform_count() {
        let change = |theme: Theme| theme.buttons(Corners::Round);
        let theme = Theme::new().buttons(Corners::Square);
        assert_eq!(
            theme.on_ios(change).on_android(change).on_web(change),
            theme
        );
        assert_eq!(theme.on(PLATFORM, change).buttons, Corners::Round);
    }
}
