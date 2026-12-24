use everyrust_ui::prelude::*;

use crate::{
    Event,
    shop::{MOST, Tea, price},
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
pub fn tea_count(label: &str, tea: &Tea, count: u32) -> Stepper<Event> {
    let id = tea.id;
    let number = |count: u32| i32::try_from(count).unwrap_or(i32::MAX);
    // The last pack goes with a swipe in the cart, so that nobody removes it by mistake.
    Stepper::new(label, number(count), 1..=number(MOST), move |count| {
        Event::TeaCounted(id.into(), count.unsigned_abs())
    })
}

pub fn tea_price(tea: &Tea) -> String {
    format!("{} for 100 g", price(tea.cents))
}
