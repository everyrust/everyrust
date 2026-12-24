use everyrust_ui::prelude::*;

use crate::Event;

/// Sections with a title that open and close. Only one is open at a time.
///
/// The model knows which one is open, and the event has the new value:
///
/// ```ignore
/// // In the model: open_section: Option<usize>
/// // In the events: SectionChanged(Option<usize>)
/// // In `update`: Event::SectionChanged(open) => model.open_section = open,
///
/// app_accordion(
///     [
///         ("Delivery", Text::new("It takes two days.")),
///         ("Returns", Text::new("Send it back in 30 days.")),
///     ],
///     model.open_section,
///     Event::SectionChanged,
/// )
/// ```
pub fn app_accordion<V: View<Event>>(
    sections: impl IntoIterator<Item = (impl Into<String>, V)>,
    open: Option<usize>,
    on_change: impl Fn(Option<usize>) -> Event,
) -> Column<Event> {
    let sections = sections
        .into_iter()
        .enumerate()
        .map(|(index, (title, content))| {
            let title = title.into();
            let is_open = open == Some(index);
            // What a screen reader says. Translate it with the rest of your app.
            let label = format!("{title}, {}", if is_open { "open" } else { "closed" });
            let icon = if is_open {
                IconName::Collapse
            } else {
                IconName::Expand
            };
            let header = Row::new()
                .child(Text::new(title).headline().fill())
                .child(Icon::new(icon, ""));
            let section = Column::new()
                .child(Card::new(header).on_press(label, on_change((!is_open).then_some(index))));
            if is_open {
                section.child(content)
            } else {
                section
            }
        });
    Column::new().children(sections)
}
