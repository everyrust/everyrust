use everyrust_maps::{Coordinate, Map, Marker};
use everyrust_ui::prelude::*;

use crate::{
    CART, Event, Model,
    shop::Tea,
    ui::{app_button, tea_count, tea_price},
};

pub fn details(tea: &Tea, model: &Model) -> Node<Event> {
    let image = Image::new(tea.image(), format!("A cup of {}", tea.name));
    if model.width.is_wide() {
        Row::new()
            .gap(Gap::Large)
            .align(Align::Start)
            .child(image)
            .child(text(tea, model).fill())
            .into()
    } else {
        Column::new().child(image).child(text(tea, model)).into()
    }
}

fn text(tea: &Tea, model: &Model) -> Column<Event> {
    let mut content = Column::new()
        .child(
            Row::new()
                .child(Text::new(tea.origin).caption().fill())
                .child(Text::new(tea_price(tea)).headline()),
        )
        .child(Text::new(tea.about));
    if let Some(saved) = &model.saved {
        let count = saved.cart.count_of(tea.id);
        let cart = match count {
            0 => Column::new()
                .child(app_button("Add to cart", Event::TeaAdded(tea.id.into())).fill()),
            count => Column::new()
                .child(tea_count("In your cart", tea, count))
                .child(app_button("Go to cart", Event::TabSelected(CART)).fill()),
        };
        // The stepper takes the place of the button, so that the user sees what happened.
        content = content.child(Animated::changing(
            if count == 0 { "add" } else { "count" },
            Transition::Fade,
            cart,
        ));
    }
    content
        .child(
            Accordion::new(model.section, Event::SectionChanged)
                .section(
                    "How to make it",
                    Column::new()
                        .child(Text::new(tea.brewing))
                        .child(Button::new("Copy", Event::RecipeCopied(tea.id.into()))),
                )
                .section("What is in it", Text::new(tea.contents))
                .section(
                    "Delivery",
                    Text::new(
                        "Two or three days in Bhutan, and about two weeks to other countries.",
                    ),
                )
                .section("Where it grows", origin(tea)),
        )
        .child(
            Row::new()
                .child(Button::new("Share", Event::SharePressed(tea.id.into())))
                .child(Button::new("About tea", Event::MorePressed)),
        )
}

/// A map of the place in a phone app, and a link to Google Maps in a browser.
fn origin(tea: &Tea) -> Map {
    let place = Coordinate::new(tea.place.0, tea.place.1);
    Map::new(tea.origin, place, 200_000.0).marker(Marker::new(tea.id, tea.origin, place))
}
