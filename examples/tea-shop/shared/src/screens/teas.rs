use everyrust_ui::prelude::*;

use super::tea;
use crate::{
    Event, Model,
    shop::{self, Filter, Kind, Sort, Tea, price},
    ui::{app_button, app_empty},
};

pub fn teas(model: &Model) -> Navigation<Event> {
    let filter = &model.filter;
    let teas = filter.teas();

    let mut content = Column::new();
    if let Some(problem) = &model.problem {
        content = content.child(Text::new(problem).caption());
    }
    let chosen = filter.summary();
    content = content.child(Animated::visible(
        chosen.is_some(),
        Transition::Fade,
        Row::new()
            .child(Text::new(chosen.unwrap_or_default()).caption().fill())
            .child(Button::new("Clear", Event::FilterCleared)),
    ));
    content = if teas.is_empty() {
        content.child(app_empty("No tea is like this"))
    } else {
        let cards = teas.iter().map(|tea| card(tea, model).key(tea.id));
        content.child(Grid::new(if model.width.is_wide() { 3 } else { 2 }).children(cards))
    };

    let mut screen = Screen::new("Teas", content)
        .search("Name or country", &filter.text, Event::Searched)
        .toolbar(Button::new("Filter", Event::FilterPressed).icon(IconName::Filter))
        .toolbar(Button::new("Scan", Event::ScanPressed));
    if model.is_filtering {
        screen = screen.sheet(filter_sheet(filter, teas.len()), Event::FilterClosed);
    }

    let navigation = Navigation::new(screen, |_| Event::TeaClosed);
    match model.open.as_deref().and_then(shop::tea) {
        Some(tea) => navigation.push(tea.id, Screen::new(tea.name, tea::details(tea, model))),
        None => navigation,
    }
}

fn card(tea: &Tea, model: &Model) -> Node<Event> {
    let saved = model.saved.as_ref();
    let text = match saved.map_or(0, |saved| saved.cart.count_of(tea.id)) {
        0 => price(tea.cents),
        count => format!("{} · {count} in cart", price(tea.cents)),
    };
    let content = Column::new()
        .gap(Gap::Small)
        // The name is below it, so a screen reader has nothing to say.
        .child(Image::new(tea.image(), ""))
        .child(Text::new(tea.name).headline())
        .child(Text::new(&text).caption());
    Card::new(content)
        .on_press(
            format!("{}, {text}", tea.name),
            Event::TeaOpened(tea.id.into()),
        )
        .into()
}

fn filter_sheet(filter: &Filter, count: usize) -> Screen<Event> {
    let label = match count {
        1 => "Show 1 tea".into(),
        _ => format!("Show {count} teas"),
    };
    let content = Column::new()
        .child(kinds(filter))
        .child(sort(filter))
        .child(app_button(label, Event::FilterClosed).fill());
    Screen::new("Filter", content)
}

fn kinds(filter: &Filter) -> MultiSelect<Event> {
    let chosen = (0..Kind::ALL.len()).filter(|index| filter.kinds.contains(&Kind::ALL[*index]));
    MultiSelect::new(
        "Kinds",
        Kind::ALL.map(Kind::name),
        chosen,
        Event::KindsChosen,
    )
}

fn sort(filter: &Filter) -> Select<Event> {
    let chosen = Sort::ALL.iter().position(|sort| *sort == filter.sort);
    Select::new(
        "Sort by",
        Sort::ALL.map(Sort::name),
        chosen,
        Event::SortChosen,
    )
}
