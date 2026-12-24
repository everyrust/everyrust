use everyrust_ui::prelude::*;

use crate::{
    CART, Event, Model,
    shop::Tea,
    ui::{app_accordion, app_button, tea_count, tea_price},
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
        content = match saved.cart.count_of(tea.id) {
            0 => content.child(app_button("Add to cart", Event::TeaAdded(tea.id.into())).fill()),
            count => content
                .child(
                    Row::new()
                        .child(Text::new("In your cart").fill())
                        .child(tea_count(tea, count)),
                )
                .child(app_button("Go to cart", Event::TabSelected(CART)).fill()),
        };
    }
    content.child(app_accordion(
        [
            ("How to make it", Text::new(tea.brewing)),
            ("What is in it", Text::new(tea.contents)),
            (
                "Delivery",
                Text::new("Two or three days in Bhutan, and about two weeks to other countries."),
            ),
        ],
        model.section,
        Event::SectionChanged,
    ))
}
