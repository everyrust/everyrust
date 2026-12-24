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
    let cart = if count == 0 {
        "Cart".into()
    } else {
        format!("Cart ({count})")
    };
    Tabs::new(model.tab, Event::TabSelected)
        .tab("Teas", IconName::List, teas::teas(model))
        .tab(cart, IconName::Add, cart::cart(model))
        .tab("Orders", IconName::Note, orders::orders(model))
        .into()
}
