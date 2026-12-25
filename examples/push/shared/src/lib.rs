//! Shows the address of the device for push notifications, and the link of the last one that the
//! user tapped.

use everyrust_core::{App, Command, render::render};
use everyrust_push::{PushAddress, StartPush, StopPush};
use everyrust_share::{CopyText, OpenSettings};
use everyrust_ui::{plugin::PluginError, prelude::*, storage::DataResult};

everyrust_ui::export_app!(Push, start = Event::Started, link = Event::LinkOpened);

/// It is there while the user wants notifications.
const STORAGE_KEY: &str = "push";

#[derive(Default)]
pub struct Push;

#[derive(Clone, Debug)]
pub enum Event {
    Started,
    Loaded(DataResult),
    Changed(bool),
    PushStarted(Result<PushAddress, PluginError>),
    PushStopped(Result<(), PluginError>),
    CopyPressed(String),
    SettingsPressed,
    LinkOpened(Link),
    Done,
}

#[derive(Default)]
pub struct Model {
    is_on: bool,
    /// An app gives it to its server at this point.
    address: Option<PushAddress>,
    error: Option<PluginError>,
    link: Option<String>,
}

impl App for Push {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => return Storage::get(STORAGE_KEY).then_send(Event::Loaded),
            // The address can be another one now, so ask at each start.
            Event::Loaded(Ok(Some(_))) => return start(model),
            // Keep it now, because the address can take long without a network.
            Event::Changed(true) => {
                return start(model)
                    .and(Storage::set(STORAGE_KEY, b"on".to_vec()).then_send(|_| Event::Done));
            }
            Event::Loaded(_) | Event::Done => return Command::done(),
            Event::Changed(false) => {
                *model = Model {
                    link: model.link.take(),
                    ..Model::default()
                };
                return render().and(StopPush {}.request().then_send(Event::PushStopped));
            }
            // The user turned it off while it started.
            Event::PushStarted(_) if !model.is_on => return Command::done(),
            Event::PushStarted(Ok(address)) => model.address = Some(address),
            Event::PushStarted(Err(error)) => {
                model.is_on = false;
                let is_denied = error == PluginError::Denied;
                model.error = Some(error);
                if is_denied {
                    return render().and(forget());
                }
            }
            Event::PushStopped(result) => {
                model.error = result.err();
                return render().and(forget());
            }
            Event::CopyPressed(text) => {
                return CopyText::new(text).request().then_send(|_| Event::Done);
            }
            Event::SettingsPressed => {
                return OpenSettings {}.request().then_send(|_| Event::Done);
            }
            Event::LinkOpened(link) => model.link = Some(link.url().to_owned()),
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        let mut content =
            Column::new().child(Toggle::new("Notifications", model.is_on, Event::Changed));
        if let Some(address) = &model.address {
            let (service, address) = match address {
                PushAddress::Apple { token, sandbox } if *sandbox => ("Apple, sandbox", token),
                PushAddress::Apple { token, .. } => ("Apple", token),
                PushAddress::Firebase { id } => ("Firebase", id),
            };
            content = content
                .child(Text::new(service).headline())
                .child(Text::new(address))
                .child(Button::new(
                    "Copy address",
                    Event::CopyPressed(address.clone()),
                ));
        }
        if model.is_on && model.address.is_none() {
            content = content.child(Text::new("Waiting for the address").caption());
        }
        if let Some(error) = &model.error {
            content = content.child(Text::new(format!("Could not do it: {error}")));
            if *error == PluginError::Denied {
                content = content.child(Button::new("Open settings", Event::SettingsPressed));
            }
        }
        if let Some(link) = &model.link {
            content = content.child(Text::new(format!("Opened {link}")).caption());
        }
        Screen::new("Push", content).into()
    }
}

fn start(model: &mut Model) -> Command<UiEffect, Event> {
    model.is_on = true;
    model.error = None;
    render().and(StartPush {}.request().then_send(Event::PushStarted))
}

fn forget() -> Command<UiEffect, Event> {
    Storage::delete(STORAGE_KEY).then_send(|_| Event::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_asks_again_at_each_start_while_it_is_on() {
        let mut model = Model::default();
        let mut command = Push.update(Event::Loaded(Ok(None)), &mut model);
        assert!(command.effects().find_map(UiEffect::into_plugin).is_none());

        let mut command = Push.update(Event::Loaded(Ok(Some(b"on".to_vec()))), &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(StartPush {}));
    }

    #[test]
    fn an_answer_after_the_user_turned_it_off_is_not_kept() {
        let mut model = Model::default();
        let _ = Push.update(Event::Changed(true), &mut model);
        let _ = Push.update(Event::Changed(false), &mut model);
        let address = PushAddress::Firebase { id: "1".into() };
        let _ = Push.update(Event::PushStarted(Ok(address)), &mut model);
        assert_eq!(model.address, None);
    }
}
