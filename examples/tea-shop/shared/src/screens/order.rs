use everyrust_ui::prelude::*;

use crate::{
    Event, Form,
    shop::Saved,
    ui::{app_button, app_total},
};

pub fn order(form: &Form, saved: &Saved) -> Screen<Event> {
    let customer = &saved.customer;
    let missing = |text: &str, problem: &str| {
        (form.is_checked && text.trim().is_empty()).then(|| Text::new(problem).caption())
    };
    let mut content = Column::new()
        .child(TextField::new("Name", &customer.name, Event::NameChanged))
        .children(missing(&customer.name, "Write your name"))
        .child(TextField::new("Address", &customer.address, Event::AddressChanged).multiline())
        .children(missing(&customer.address, "Write where the tea should go"))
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
