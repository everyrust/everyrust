use everyrust_ui::prelude::*;

/// The title of a part of a screen. It takes the free width, so that a button next to it
/// is on the other side.
pub fn app_title<Event>(text: impl Into<String>) -> Node<Event> {
    Text::new(text).title().fill()
}
