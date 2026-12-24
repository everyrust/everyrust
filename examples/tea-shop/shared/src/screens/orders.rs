use everyrust_ui::prelude::*;

use crate::{
    Event, Model, Question,
    shop::{Order, price},
    ui::{Tile, app_bento, app_empty},
};

pub fn orders(model: &Model) -> Screen<Event> {
    let orders = model.saved.as_ref().map_or(&[][..], |saved| &saved.orders);
    let Some(last) = orders.first() else {
        return Screen::new("Orders", app_empty("You have no orders yet"));
    };
    let list = List::new(orders, |order| order.number.to_string(), row).action(
        "Order again",
        IconName::Add,
        Event::OrderRepeated,
    );
    let content = Column::new()
        .child(summary(orders, last, model.width))
        .child(list);
    let screen = Screen::new("Orders", content);
    match model.question {
        Some(Question::NotSold) => screen.alert(
            Alert::new("We can't repeat this order", "OK", Event::QuestionClosed)
                .message("Please choose the teas in the shop."),
        ),
        _ => screen,
    }
}

fn summary(orders: &[Order], last: &Order, width: Width) -> Grid<Event> {
    let spent = orders.iter().map(|order| order.cents).sum();
    let tile = |title: &str, text: String| {
        Column::new()
            .gap(Gap::Small)
            .child(Text::new(title).caption())
            .child(Text::new(text).headline())
    };
    // The same as the button of a row, which not everybody finds.
    let again = Row::new()
        .child(tile("Order the last one again", last.packs.join(", ")).fill())
        .child(Icon::new(IconName::Add, ""));
    let again = Card::new(again).on_press(
        "Order the last one again",
        Event::OrderRepeated(last.number.to_string()),
    );
    app_bento(
        width,
        [
            Tile::Small(Card::new(tile("Orders", orders.len().to_string()))),
            Tile::Small(Card::new(tile("Spent", price(spent)))),
            Tile::Wide(again),
        ],
    )
}

fn row(order: &Order) -> Column<Event> {
    let customer = &order.customer;
    let to: Vec<_> = [customer.name.as_str()]
        .into_iter()
        .chain(customer.address.lines())
        // Orders from before the form had a town have none.
        .chain([customer.town.as_str()])
        .filter(|line| !line.is_empty())
        .collect();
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
        .child(Text::new(format!("To {}", to.join(", "))).caption());
    if let Some(day) = order.delivery {
        content = content.child(
            Row::new()
                .gap(Gap::Small)
                .child(Text::new("Delivery:").caption())
                .child(Text::date(day).caption()),
        );
    }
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
