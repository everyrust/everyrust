use everyrust_ui::prelude::*;

use crate::Event;

/// The main action. Its color and corners are in `theme.rs`.
pub fn app_button(label: impl Into<String>, event: Event) -> Button<Event> {
    Button::new(label, event).primary()
}

/// An action that removes something.
pub fn app_delete_button(label: &str, event: Event) -> Button<Event> {
    Button::new(label, event).destructive()
}
