/// Whether the user sees the app.
///
/// Give [`export_app!`](crate::export_app) an event for it. The app gets the event only when it
/// changes: when the user goes to another app or locks the screen, and when they come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// The app is on screen. Each app starts with this, except when the platform starts it
    /// without a window for work in the background: then the app gets `Background` right after
    /// its `start` event.
    #[default]
    Foreground,
    /// The app is not on screen. The platform can end it at any time without another event, so
    /// save now what has to stay, and don't start long work.
    Background,
}

/// Time that the platform gives the app for its work in the background, with the name of that
/// work. The plugin `everyrust_background` plans such work.
///
/// Give [`export_app!`](crate::export_app) an event for it as `background`. The platform can start
/// the app for it without a window, and then the app gets its `start` event and
/// [`Phase::Background`] first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundTime {
    /// The work with this name can run now. Say `FinishTask` of `everyrust_background` when it is
    /// done.
    Started(String),
    /// The time for the work with this name is over, before the app said that it is done. The
    /// platform ends the run as failed and can stop the app soon, so stop the work now.
    Ended(String),
}
