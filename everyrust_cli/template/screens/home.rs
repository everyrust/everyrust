use everyrust_ui::prelude::*;

use crate::{
    Event, Model,
    ui::{app_button, app_delete_button, app_title},
};

pub fn home(model: &Model) -> Screen<Event> {
    let mut content = Column::new();
    if let Some(count) = model.count {
        content = content
            .child(
                Row::new()
                    .child(app_title(format!("Count: {count}")))
                    .child(app_button("Add", Event::AddPressed)),
            )
            .child(app_delete_button("Reset", Event::ResetPressed));
    }
    if let Some(problem) = &model.problem {
        content = content.child(Text::new(problem).caption());
    }
    Screen::new("{{display}}", content)
}
