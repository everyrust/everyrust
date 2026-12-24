use everyrust_ui::prelude::*;

use super::tea;
use crate::{
    Event, Model,
    shop::{self, Tea},
    ui::{app_empty, tea_price, tea_summary},
};

pub fn teas(model: &Model) -> Navigation<Event> {
    let mut content = Column::new();
    if let Some(problem) = &model.problem {
        content = content.child(Text::new(problem).caption());
    }
    content = content.child(TextField::new(
        "Search by name or country",
        &model.search,
        Event::Searched,
    ));
    let list = List::new(shop::search(&model.search), |tea| tea.id, row);
    let open = model.open.as_deref().and_then(shop::tea);

    if model.width.is_wide() {
        let detail = match open {
            // On a phone, the name is the title of the screen.
            Some(tea) => Column::new()
                .child(Text::new(tea.name).title())
                .child(tea::details(tea, model))
                .key(tea.id),
            None => app_empty("Choose a tea").key(""),
        };
        let content = content.child(Row::new().gap(Gap::Large).child(list).child(detail));
        return Navigation::new(Screen::new("Teas", content), |_| Event::TeaClosed);
    }

    if shop::search(&model.search).next().is_none() {
        content = content.child(app_empty("No tea has this name"));
    }
    let navigation = Navigation::new(Screen::new("Teas", content.child(list)), |_| {
        Event::TeaClosed
    });
    match open {
        Some(tea) => navigation.push(tea.id, Screen::new(tea.name, tea::details(tea, model))),
        None => navigation,
    }
}

fn row(tea: &Tea) -> Button<Event> {
    let text = format!("{} · {}", tea.origin, tea_price(tea));
    Button::new(tea.name, Event::TeaOpened(tea.id.into())).content(tea_summary(tea, text))
}
