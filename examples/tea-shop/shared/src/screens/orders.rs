use everyrust_device::Device;
use everyrust_ui::prelude::*;
use everyrust_unlock::Lock;

use crate::{
    Event, Model, Question,
    shop::{Order, price},
    ui::{Tile, app_bento, app_empty},
};

pub fn orders(model: &Model) -> Screen<Event> {
    if model.are_orders_hidden() {
        let unlock = format!("Unlock with {}", name(model.lock));
        let content =
            app_empty("Your orders are locked").child(Button::new(unlock, Event::UnlockPressed));
        return Screen::new("Orders", content);
    }
    let orders = model.saved.as_ref().map_or(&[][..], |saved| &saved.orders);
    let Some(last) = orders.first() else {
        let content = app_empty("You have no orders yet")
            .child(Button::new("Open a copy", Event::CopyOpened));
        return Screen::new("Orders", content);
    };
    let list = List::new(orders, |order| order.number.to_string(), row).action(
        "Order again",
        IconName::Add,
        Event::OrderRepeated,
    );
    let mut content = Column::new()
        .child(summary(orders, last, model.width))
        .child(list)
        .child(
            Row::new()
                .child(Button::new("Save a copy", Event::CopySaved))
                .child(Button::new("Open a copy", Event::CopyOpened)),
        );
    if model.lock.is_some() {
        let is_locked = model.saved.as_ref().is_some_and(|saved| saved.is_locked);
        let label = format!("Lock with {}", name(model.lock));
        content = content.child(Toggle::new(label, is_locked, Event::LockChanged));
    }
    if let Some(device) = &model.device {
        content = content.child(Text::new(about(device)).caption());
    }
    let screen = Screen::new("Orders", content);
    match model.question {
        Some(Question::NotSold) => screen.alert(
            Alert::new("We can't repeat this order", "OK", Event::QuestionClosed)
                .message("Please choose the teas in the shop."),
        ),
        _ => screen,
    }
}

const fn name(lock: Option<Lock>) -> &'static str {
    match lock {
        Some(Lock::FaceId) => "Face ID",
        Some(Lock::TouchId) => "Touch ID",
        _ => "your screen lock",
    }
}

/// What we ask for when somebody needs help: `Tea Shop 1.0 (1) · iOS 18.5 · iPhone17,1 · en-US`.
fn about(device: &Device) -> String {
    let mut app = String::from("Tea Shop");
    if let Some(version) = &device.app_version {
        app = format!("{app} {version}");
    }
    if let Some(build) = &device.app_build {
        app = format!("{app} ({build})");
    }
    let system = device.system_version.as_deref().unwrap_or_default();
    let system = format!("{} {system}", device.platform);
    let parts = [
        Some(app.as_str()),
        Some(system.trim_end()),
        device.model.as_deref(),
        device.languages.first().map(String::as_str),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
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
