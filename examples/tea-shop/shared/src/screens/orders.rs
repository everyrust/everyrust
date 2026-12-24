use everyrust_ui::prelude::*;

use crate::{
    Event, Model,
    shop::{Order, price},
    ui::app_empty,
};

pub fn orders(model: &Model) -> Screen<Event> {
    let orders = model.saved.as_ref().map_or(&[][..], |saved| &saved.orders);
    if orders.is_empty() {
        return Screen::new("Orders", app_empty("You have no orders yet"));
    }
    Screen::new(
        "Orders",
        List::new(orders, |order| order.number.to_string(), row),
    )
}

fn row(order: &Order) -> Column<Event> {
    let customer = &order.customer;
    let address = customer.address.lines().collect::<Vec<_>>().join(", ");
    let mut content = Column::new()
        .gap(Gap::Small)
        .child(
            Row::new()
                .child(
                    Text::new(format!("Order {}", order.number))
                        .headline()
                        .fill(),
                )
                .child(Text::new(price(order.cents))),
        )
        .child(Text::new(order.packs.join("\n")))
        .child(Text::new(format!("To {}, {}", customer.name, address)).caption());
    if let Some(message) = &order.gift {
        let text = if message.is_empty() {
            "A gift".into()
        } else {
            format!("A gift: {message}")
        };
        content = content.child(Text::new(text).caption());
    }
    content
}
