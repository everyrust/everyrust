use everyrust_core::{Command, Request, capability::Operation};

/// A short text that goes away by itself, such as after something was done.
///
/// ```
/// # use everyrust_core::Command;
/// # use everyrust_ui::prelude::*;
/// # enum Event { UndoPressed }
/// # let command: Command<UiEffect, Event> =
/// Message::new("Note deleted")
///     .action("Undo", Event::UndoPressed)
///     .show()
/// # ;
/// ```
///
/// Not everybody sees it, and some platforms have no place for it. Show the result on the
/// screen too, let the user do the action elsewhere too, and use an
/// [`Alert`](crate::Alert) for what they have to know.
#[derive(Debug, Clone)]
#[must_use = "`show` makes a command of it"]
pub struct Message<Event> {
    text: String,
    action: Option<(String, Event)>,
}

impl<Event> Message<Event> {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: None,
        }
    }

    /// A button next to the text, with one or two words. The message then stays longer.
    pub fn action(mut self, label: impl Into<String>, on_press: Event) -> Self {
        self.action = Some((label.into(), on_press));
        self
    }

    /// Shows it in place of the last message, if that is still there.
    pub fn show<Effect>(self) -> Command<Effect, Event>
    where
        Effect: Send + From<Request<MessageOperation>> + 'static,
        Event: Send + 'static,
    {
        let (action, on_press) = self.action.unzip();
        let operation = MessageOperation {
            text: self.text,
            action,
        };
        Command::new(|context| async move {
            let is_pressed = context.request_from_shell(operation).await;
            if let (true, Some(event)) = (is_pressed, on_press) {
                context.send_event(event);
            }
        })
    }
}

/// The request that [`Message::show`] makes. The answer is whether the user pressed the
/// button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageOperation {
    pub text: String,
    /// The label of the button.
    pub action: Option<String>,
}

impl Operation for MessageOperation {
    type Output = bool;
}
