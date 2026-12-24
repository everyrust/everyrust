//! Puts the features together. Each one has its own state and events, and this file only
//! passes them on.

use everyrust_core::{App, Command, render::render};
use everyrust_ui::prelude::*;

use crate::{
    core::{env::Flavor, i18n, logger},
    features::{notes, settings},
};

#[derive(Default)]
pub struct Root;

/// What the app knows.
#[derive(Default)]
pub struct Model {
    tab: usize,
    notes: notes::State,
    settings: settings::State,
}

/// What can happen.
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    TabSelected(usize),
    Notes(notes::Event),
    Settings(settings::Event),
}

impl From<notes::Event> for Event {
    fn from(event: notes::Event) -> Self {
        Self::Notes(event)
    }
}

impl From<settings::Event> for Event {
    fn from(event: settings::Event) -> Self {
        Self::Settings(event)
    }
}

impl App for Root {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => {
                logger::start();
                log::info!("started, {:?}", Flavor::CURRENT);
                notes::start()
                    .map_event(Event::Notes)
                    .and(settings::start().map_event(Event::Settings))
            }
            Event::TabSelected(tab) => {
                model.tab = tab;
                render()
            }
            Event::Notes(event) => notes::update(event, &mut model.notes).map_event(Event::Notes),
            Event::Settings(event) => {
                settings::update(event, &mut model.settings).map_event(Event::Settings)
            }
        }
    }

    fn view(&self, model: &Model) -> Node<Event> {
        let text = i18n::strings(model.settings.language());
        Tabs::new(model.tab, Event::TabSelected)
            .tab(
                text.notes.title,
                IconName::Note,
                notes::screen(&model.notes, text),
            )
            .tab(
                text.settings.title,
                IconName::Settings,
                settings::screen(&model.settings, text),
            )
            .into()
    }
}
