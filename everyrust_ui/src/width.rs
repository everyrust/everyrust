/// How wide the app's window is, for an app that arranges its screens in two ways.
///
/// It is about the window and not the device: a tablet that shows two apps next to each
/// other can be narrow, and a phone that is held sideways can be wide.
///
/// Give [`export_app!`](crate::export_app) an event for it, and keep it in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Width {
    /// Room for one thing at a time, such as a phone. Each app starts with this.
    #[default]
    Narrow,
    /// Room for two things next to each other, such as a tablet or a computer.
    Wide,
}

impl Width {
    /// In points on iOS, `dp` on Android and CSS pixels in a browser. These have about
    /// the same size. `style.css` has the same number.
    const WIDE: u32 = 768;

    pub(crate) const fn of(points: u32) -> Self {
        if points < Self::WIDE {
            Self::Narrow
        } else {
            Self::Wide
        }
    }

    #[must_use]
    pub const fn is_wide(self) -> bool {
        matches!(self, Self::Wide)
    }
}
