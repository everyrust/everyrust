//! The start of the app. `app.rs` puts the features together, `features` has one folder for
//! each of them, and `core` has what they share.

pub mod app;
pub mod core;
pub mod features;

everyrust_ui::export_app!(
    app::Root,
    start = app::Event::Started,
    theme = crate::core::theme::theme()
);
