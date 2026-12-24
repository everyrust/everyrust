/// Whether the user sees the app.
///
/// Give [`export_app!`](crate::export_app) an event for it. The app gets the event only when it
/// changes: when the user goes to another app or locks the screen, and when they come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// The app is on screen. Each app starts with this.
    #[default]
    Foreground,
    /// The app is not on screen. The platform can end it at any time without another event, so
    /// save now what has to stay, and don't start long work.
    Background,
}
