use everyrust_ui::prelude::*;

use crate::{
    Event,
    shop::{Tea, price},
};

/// The picture, the name and a line of text.
pub fn tea_summary(tea: &Tea, text: impl Into<String>) -> Row<Event> {
    Row::new()
        // The name is next to it, so a screen reader has nothing to say.
        .child(Image::new(tea.image(), "").small())
        .child(
            Column::new()
                .gap(Gap::None)
                .child(Text::new(tea.name).headline())
                .child(Text::new(text).caption())
                .fill(),
        )
}

/// How many packs are in the cart, with buttons to change that.
pub fn tea_count(tea: &Tea, count: u32) -> Row<Event> {
    Row::new()
        .gap(Gap::Small)
        // The last pack goes with a swipe in the cart, so that nobody removes it by mistake.
        .child(Button::new("−", Event::TeaTaken(tea.id.into())).disabled(count == 1))
        .child(Text::new(count.to_string()))
        .child(Button::new("+", Event::TeaAdded(tea.id.into())))
}

pub fn tea_price(tea: &Tea) -> String {
    format!("{} for 100 g", price(tea.cents))
}
