//! What a user does in the shop, with the SQL of the app in a real database.

use everyrust_core::{App, Command};
use everyrust_db::testing::TestDatabase;
use everyrust_ui::UiEffect;
use offline_shop::{Event, Model, Shop};
use serde_json::Value;

#[derive(Default)]
struct Phone {
    database: TestDatabase,
    model: Model,
}

impl Phone {
    fn send(&mut self, event: Event) {
        let mut command = Shop.update(event, &mut self.model);
        self.answer(&mut command);
    }

    fn answer(&mut self, command: &mut Command<UiEffect, Event>) {
        let effects: Vec<_> = command.effects().collect();
        for mut request in effects.into_iter().filter_map(UiEffect::into_database) {
            let result = self.database.run(&request.operation);
            request.resolve(result).unwrap();
        }
        let events: Vec<_> = command.events().collect();
        for event in events {
            self.send(event);
        }
    }

    /// Everything on the screen.
    fn screen(&self) -> String {
        fn collect(node: &everyrust_ui::Node<Event>, all: &mut String) {
            let widget: Value = serde_json::to_value(node.widget()).unwrap();
            for name in ["title", "value", "label", "badge"] {
                if let Some(text) = widget.get(name) {
                    all.push_str(&format!("{text}\n"));
                }
            }
            node.children().iter().for_each(|child| collect(child, all));
        }
        let mut all = String::new();
        collect(&Shop.view(&self.model), &mut all);
        all
    }

    fn shows(&self, text: &str) {
        let screen = self.screen();
        assert!(screen.contains(text), "{text} is not in\n{screen}");
    }
}

fn opened() -> Phone {
    let mut phone = Phone::default();
    phone.send(Event::Started);
    phone
}

#[test]
fn a_product_is_found_and_sold() {
    let mut phone = opened();
    phone.shows("Druk red rice 1\"");
    phone.shows("Nu. 5.00 · 1 left");

    phone.send(Event::SearchChanged("TEA 42".into()));
    phone.shows("Druk butter tea 42");
    assert!(!phone.screen().contains("rice"));

    phone.send(Event::SearchChanged(String::new()));
    phone.send(Event::SellPressed(1));
    phone.shows("Nu. 5.00 · 0 left");
    phone.shows("#1 Druk red rice 1");
    phone.shows("1 sold, 1 to send");
}

#[test]
fn what_is_not_there_is_not_sold() {
    let mut phone = opened();
    phone.send(Event::SellPressed(1));
    phone.send(Event::SellPressed(1));
    phone.shows("There is none left");
    // There is no second bill either.
    phone.shows("1 sold, 1 to send");
    phone.send(Event::ProblemClosed);
    assert!(!phone.screen().contains("none left"));
    phone.send(Event::SellPressed(2));
    phone.shows("2 sold, 2 to send");
}

#[test]
fn everything_is_there_after_a_restart() {
    let mut phone = opened();
    phone.send(Event::SellPressed(1));
    phone.model = Model::default();
    phone.send(Event::Started);
    phone.shows("1 sold, 1 to send");
    phone.shows("Nu. 5.00 · 0 left");
}
