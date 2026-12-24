use everyrust_ui::prelude::*;

use crate::{
    Event, Form,
    shop::{Problems, Saved},
    ui::{app_button, app_total},
};

pub fn order(form: &Form, saved: &Saved) -> Screen<Event> {
    let customer = &saved.customer;
    let problems = if form.is_checked {
        customer.problems()
    } else {
        Problems::default()
    };
    let mut content = Column::new()
        .child(
            TextField::new("Name", &customer.name, Event::NameChanged)
                .kind(FieldKind::Name)
                .error(problems.name),
        )
        .child(
            TextField::new("Email", &customer.email, Event::EmailChanged)
                .kind(FieldKind::Email)
                .error(problems.email),
        )
        .child(
            TextField::new("Address", &customer.address, Event::AddressChanged)
                .multiline()
                .kind(FieldKind::Address)
                .error(problems.address),
        )
        .child(Toggle::new("It's a gift", form.is_gift, Event::GiftChanged));
    if form.is_gift {
        content = content.child(TextField::new(
            "Message on the card",
            &form.message,
            Event::MessageChanged,
        ));
    }
    let content = content
        .child(app_total(saved.cart.total()))
        .child(app_button("Send order", Event::OrderSent).fill());
    Screen::new("Your order", content)
}
