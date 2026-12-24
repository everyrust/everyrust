use everyrust_ui::prelude::*;

/// The main action. Its color and corners are in `core/theme`.
pub fn app_button<Event>(label: &str, event: Event) -> Button<Event> {
    Button::new(label, event).primary()
}

/// An action that removes something.
pub fn app_delete_button<Event>(label: &str, event: Event) -> Button<Event> {
    Button::new(label, event).destructive()
}
