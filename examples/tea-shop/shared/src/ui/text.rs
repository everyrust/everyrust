use everyrust_ui::prelude::*;

use crate::Event;

/// What a screen without content says.
pub fn app_empty(text: &str) -> Column<Event> {
    Column::new()
        .align(Align::Center)
        .child(Text::new(text).caption())
}

/// A price on the right, with what it is for.
pub fn app_total(cents: u32) -> Row<Event> {
    Row::new()
        .child(Text::new("Total").headline().fill())
        .child(Text::new(crate::shop::price(cents)).headline())
}
