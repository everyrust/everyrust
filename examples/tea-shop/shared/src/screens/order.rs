use everyrust_share::PasteButton;
use everyrust_ui::{plugin::PluginError, prelude::*};

use crate::{
    Event, Form,
    shop::{Problems, Saved, TOWNS, delivery_days},
    ui::{app_autocomplete, app_button, app_total},
};

/// `can_remind` is false where the platform has no notifications that an app can plan.
pub fn order(form: &Form, saved: &Saved, today: Option<Date>, can_remind: bool) -> Screen<Event> {
    let customer = &saved.customer;
    let problems = if form.is_checked {
        customer.problems()
    } else {
        Problems::default()
    };
    let is_missing = form.is_checked && form.delivery.is_none();
    let mut delivery = DatePicker::new("Delivery day", form.delivery, Event::DeliveryChosen)
        .error(is_missing.then_some("Choose a day"));
    if let Some(today) = today {
        delivery = delivery.range(delivery_days(today));
    }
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
        .child(
            app_autocomplete("Town", &customer.town, TOWNS, Event::TownChanged)
                .error(problems.town),
        )
        .child(delivery);
    if can_remind {
        content = content.child(Toggle::new(
            "Remind me on that day",
            form.is_reminded,
            Event::ReminderChanged,
        ));
        if let Some(problem) = &form.reminder_problem {
            content = match problem {
                PluginError::Denied => content
                    .child(Text::new("Allow notifications in the settings first").caption())
                    .child(Button::new("Open settings", Event::SettingsPressed)),
                problem => content.child(Text::new(problem.to_string()).caption()),
            };
        }
    }
    content = content.child(Toggle::new("It's a gift", form.is_gift, Event::GiftChanged));
    if form.is_gift {
        content = content
            .child(TextField::new(
                "Message on the card",
                &form.message,
                Event::MessageChanged,
            ))
            .child(PasteButton::node("Paste", Event::MessagePasted));
        content = match &form.photo {
            None => content
                .child(Button::new("Take a photo", Event::CameraPressed))
                .child(Button::new("Choose a photo", Event::PhotoPressed)),
            Some(photo) => content.child(photo.image("Your photo for the card")).child(
                Row::new()
                    .child(Button::new("Change photo", Event::PhotoPressed))
                    .child(Button::new("Remove photo", Event::PhotoRemoved).destructive()),
            ),
        };
        if let Some(problem) = &form.photo_problem {
            content = match problem {
                PluginError::Denied => content
                    .child(Text::new("Allow the camera in the settings to take a photo").caption())
                    .child(Button::new("Open settings", Event::SettingsPressed)),
                PluginError::Unavailable => {
                    content.child(Text::new("There is no camera here").caption())
                }
                problem => content.child(Text::new(problem.to_string()).caption()),
            };
        }
        content = match &form.video {
            None => content.child(Button::new("Choose a video", Event::VideoPressed)),
            Some(video) => content
                .child(video.player("Your video for the card"))
                .child(
                    Row::new()
                        .child(Button::new("Change video", Event::VideoPressed))
                        .child(Button::new("Remove video", Event::VideoRemoved).destructive()),
                ),
        };
        if let Some(problem) = &form.video_problem {
            content = content.child(Text::new(problem.to_string()).caption());
        }
        content = voice(form, content);
    }
    let content = content
        .child(Checkbox::new(
            "Keep my name and address for the next order",
            form.is_kept,
            Event::KeepChanged,
        ))
        .child(app_total(saved.cart.total()))
        .child(app_button("Send order", Event::OrderSent).fill());
    Screen::new("Your order", content)
}

/// A message that the user records for the card, and can listen to.
fn voice(form: &Form, mut content: Column<Event>) -> Column<Event> {
    content = match &form.voice {
        _ if form.is_recording => content.child(Button::new("Stop recording", Event::StopPressed)),
        None => content.child(Button::new("Record a message", Event::RecordPressed)),
        Some(voice) => content
            .child(voice.player("Your message for the card"))
            .child(
                Row::new()
                    .child(Button::new("Record again", Event::RecordPressed))
                    .child(Button::new("Remove message", Event::VoiceRemoved).destructive()),
            ),
    };
    if let Some(problem) = &form.voice_problem {
        content = match problem {
            PluginError::Denied => content
                .child(
                    Text::new("Allow the microphone in the settings to record a message").caption(),
                )
                .child(Button::new("Open settings", Event::SettingsPressed)),
            PluginError::Unavailable => {
                content.child(Text::new("There is no microphone here").caption())
            }
            problem => content.child(Text::new(problem.to_string()).caption()),
        };
    }
    content
}
