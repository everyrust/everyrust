//! One file for each screen.

mod cart;
mod order;
mod orders;
mod tea;
mod teas;

use everyrust_ui::prelude::*;

use crate::{Event, Model};

pub fn all(model: &Model) -> Node<Event> {
    let count = model.saved.as_ref().map_or(0, |saved| saved.cart.count());
    Tabs::new(model.tab, Event::TabSelected)
        .tab("Teas", IconName::List, teas::teas(model))
        .tab("Cart", IconName::Cart, cart::cart(model))
        .badge(count)
        .tab("Orders", IconName::Note, orders::orders(model))
        .into()
}
