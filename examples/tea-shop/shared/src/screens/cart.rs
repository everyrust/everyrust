use everyrust_device::Platform;
use everyrust_ui::prelude::*;

use super::order;
use crate::{
    Event, Model, Question,
    shop::price,
    ui::{app_button, app_delete_button, app_empty, app_total, tea_count, tea_summary},
};

pub fn cart(model: &Model) -> Screen<Event> {
    let Some(saved) = &model.saved else {
        return Screen::new("Cart", app_empty(model.problem.as_deref().unwrap_or("")));
    };
    let screen = if saved.cart.is_empty() {
        Screen::new("Cart", app_empty("Your cart is empty"))
    } else {
        let list = List::new(
            saved.cart.teas(),
            |(tea, _)| tea.id,
            |(tea, count)| {
                Row::new()
                    .child(tea_summary(tea, price(tea.cents * count)).fill())
                    .child(tea_count(tea.name, tea, count).compact())
            },
        )
        .on_delete(Event::TeaRemoved);
        let content = Column::new()
            .child(list)
            .child(app_total(saved.cart.total()))
            .child(app_button("Order", Event::OrderPressed).fill());
        Screen::new("Cart", content)
            .toolbar(Button::new("Empty", Event::EmptyPressed).icon(IconName::Delete))
    };
    let screen = match &model.form {
        Some(form) => {
            let platform = model.device.as_ref().map(|device| device.platform);
            let can_remind = matches!(platform, Some(Platform::Ios | Platform::Android));
            let order = order::order(form, saved, model.today, can_remind);
            screen.sheet(order, Event::OrderClosed)
        }
        None => screen,
    };
    match model.question {
        Some(Question::Ordered(number)) => screen.alert(
            Alert::new(
                format!("Order {number} is saved"),
                "OK",
                Event::QuestionClosed,
            )
            .message("This shop is an example, so nobody sends you tea.")
            .action(Button::new("Show orders", Event::OrdersPressed)),
        ),
        Some(Question::EmptyCart) => screen.alert(
            Alert::new("Empty your cart?", "Keep", Event::QuestionClosed)
                .action(app_delete_button("Empty", Event::CartEmptied)),
        ),
        // The screen with the orders shows it.
        Some(Question::NotSold) | None => screen,
    }
}
