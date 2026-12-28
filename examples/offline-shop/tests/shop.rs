//! What a user does in the shop, with the SQL of the app in a real database, and a server that
//! can be switched off.

use std::collections::HashMap;
use std::time::Duration;

use everyrust_background::{FinishTask, ScheduleTask};
use everyrust_core::{App, Command};
use everyrust_db::testing::TestDatabase;
use everyrust_ui::BackgroundTime::{Ended, Started};
use everyrust_ui::UiEffect;
use everyrust_ui::http::HttpError;
use everyrust_ui::http::protocol::{HttpRequest, HttpResponse, HttpResult};
use everyrust_ui::plugin::{Call, PluginOperation};
use offline_shop::{Event, Model, SEND_BILLS, Shop};
use serde_json::{Value, json};

#[derive(Default)]
struct Phone {
    database: TestDatabase,
    model: Model,
    is_online: bool,
    /// The bills that the server has, with their keys.
    server: HashMap<String, Value>,
    /// What the app asked the plugins for.
    plugins: Vec<PluginOperation>,
}

impl Phone {
    fn send(&mut self, event: Event) {
        let mut command = Shop.update(event, &mut self.model);
        self.answer(&mut command);
    }

    fn answer(&mut self, command: &mut Command<UiEffect, Event>) {
        loop {
            let effects: Vec<_> = command.effects().collect();
            let events: Vec<_> = command.events().collect();
            if effects.is_empty() && events.is_empty() {
                return;
            }
            for effect in effects {
                match effect {
                    UiEffect::Database(mut request) => {
                        let result = self.database.run(&request.operation);
                        request.resolve(result).unwrap();
                    }
                    UiEffect::Http(mut request) => {
                        let result = self.serve(&request.operation);
                        request.resolve(result).unwrap();
                    }
                    UiEffect::Plugin(mut request) => {
                        self.plugins.push(request.operation.clone());
                        request.resolve(Ok("null".into())).unwrap();
                    }
                    _ => {}
                }
            }
            for event in events {
                self.send(event);
            }
        }
    }

    fn serve(&mut self, request: &HttpRequest) -> HttpResult {
        if !self.is_online {
            return HttpResult::Err(HttpError::Io("offline".into()));
        }
        assert_eq!(request.method, "POST");
        assert!(request.url.ends_with("/bills"));
        let bill: Value = serde_json::from_slice(&request.body).unwrap();
        let mut headers = request.headers.iter();
        let key = headers.find(|header| header.name == "Idempotency-Key");
        let (status, body) = if bill["product"] == 3 {
            (422, "This is not sold any more".into())
        } else {
            self.server.insert(key.unwrap().value.clone(), bill);
            (
                201,
                json!({ "receipt": 1000 + self.server.len() }).to_string(),
            )
        };
        HttpResult::Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body: body.into(),
        })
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

    /// The last call of a plugin of this kind.
    fn asked<C: Call>(&self) -> Option<C> {
        self.plugins.iter().rev().find_map(PluginOperation::read)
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

#[test]
fn the_server_gets_the_bills_when_there_is_a_network_again() {
    let mut phone = opened();
    phone.send(Event::SellPressed(1));
    phone.send(Event::SellPressed(2));
    phone.shows("Waiting");
    phone.shows("The shop can't be reached");
    phone.is_online = true;
    phone.send(Event::OnlineChanged(true));
    phone.shows("2 sold, 0 to send");
    phone.shows("Receipt 1001");
    phone.shows("Receipt 1002");
    assert!(!phone.screen().contains("Send now"));
    assert_eq!(phone.server.len(), 2);
    // With a network, a bill is there at once.
    phone.send(Event::SellPressed(4));
    phone.shows("Receipt 1003");
}

#[test]
fn a_refused_bill_can_be_undone() {
    let mut phone = opened();
    phone.is_online = true;
    phone.shows("Nu. 5.74 · 15 left");
    phone.send(Event::SellPressed(3));
    phone.send(Event::SellPressed(4));
    phone.shows("Refused: This is not sold any more");
    phone.shows("2 sold, 1 to send");
    phone.shows("Nu. 5.74 · 14 left");

    let refused = phone.model.bills.iter().find(|bill| bill.error.is_some());
    let job = refused.and_then(|bill| bill.job.clone()).unwrap();
    phone.send(Event::RetryPressed(job.clone()));
    phone.shows("Refused: This is not sold any more");
    phone.send(Event::UndoPressed(job));
    phone.shows("1 sold, 0 to send");
    phone.shows("Nu. 5.74 · 15 left");
}

#[test]
fn the_bills_are_sent_in_the_background() {
    let mut phone = opened();
    let planned = phone.asked::<ScheduleTask>();
    let hourly = ScheduleTask::every(SEND_BILLS, Duration::from_secs(3600));
    assert_eq!(planned, Some(hourly.needs_network()));
    phone.send(Event::SellPressed(1));

    // The system starts the app without a window, and there is no network.
    phone.model = Model::default();
    phone.send(Event::Started);
    phone.plugins.clear();
    phone.send(Event::Background(Started(SEND_BILLS.into())));
    let finished = phone.asked::<FinishTask>();
    assert_eq!(finished, Some(FinishTask::new(SEND_BILLS).failed()));

    phone.is_online = true;
    phone.plugins.clear();
    phone.send(Event::Background(Started(SEND_BILLS.into())));
    let finished = phone.asked::<FinishTask>();
    assert_eq!(finished, Some(FinishTask::new(SEND_BILLS)));
    assert_eq!(phone.server.len(), 1);
}

#[test]
fn the_app_stops_when_the_time_in_the_background_is_over() {
    let mut phone = opened();
    phone.plugins.clear();
    phone.send(Event::Background(Ended(SEND_BILLS.into())));
    assert_eq!(phone.asked::<FinishTask>(), None);
}
