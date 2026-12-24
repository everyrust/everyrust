//! The app's own widgets. Use these in the screens, so that a change here changes the
//! whole app. `everyrust add` puts more of them here.

mod button;
mod text;

pub use button::{app_button, app_delete_button};
pub use text::app_title;
