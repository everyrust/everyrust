//! Two phones with a real database each, and one server in memory.

use std::{
    cell::RefCell,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use everyrust_core::Command;
use everyrust_db::testing::TestDatabase;
use everyrust_http::HttpError;
use everyrust_http::protocol::{HttpRequest, HttpResponse, HttpResult};
use everyrust_sync::testing::{Merge, TestServer};
use everyrust_sync::{Outbox, Report, Sender, Server, Stopped, Synced};
use everyrust_ui::{Database, DatabaseError, Statement, UiEffect, params};
use serde_json::json;

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE product (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            stock INTEGER NOT NULL DEFAULT 0,
            -- Only on this phone.
            favourite INTEGER NOT NULL DEFAULT 0
        )",
        everyrust_sync::TABLE,
        everyrust_sync::REPLICA,
    ],
);
const PRODUCT: Synced = Synced::new("product", &["name", "stock"]);
const OUTBOX: Outbox = Outbox::new(SHOP).receive(&[PRODUCT]);

type Product = (String, String, i64);

#[derive(Debug)]
enum Event {
    Saved(Result<Vec<u64>, DatabaseError>),
    Products(Result<Vec<Product>, DatabaseError>),
    Synced(Report),
}

type Work = Command<UiEffect, Event>;

#[derive(Default)]
struct Phone {
    database: TestDatabase,
    sender: Sender,
}

impl Phone {
    /// Answers the database, and gives the requests for the server.
    fn run(&self, work: &mut Work) -> Vec<everyrust_core::Request<HttpRequest>> {
        let mut http = Vec::new();
        loop {
            let effects: Vec<_> = work.effects().collect();
            if effects.is_empty() {
                return http;
            }
            for effect in effects {
                match effect {
                    UiEffect::Database(mut request) => {
                        let result = self.database.run(&request.operation);
                        request.resolve(result).unwrap();
                    }
                    UiEffect::Http(request) => http.push(request),
                    _ => panic!("not needed here"),
                }
            }
        }
    }

    fn save(&self, statements: Vec<Statement>) {
        let mut work = SHOP.transaction(statements).then_send(Event::Saved);
        assert!(self.run(&mut work).is_empty());
        let event = work.events().next().unwrap();
        assert!(matches!(event, Event::Saved(Ok(_))), "{event:?}");
    }

    fn products(&self) -> Vec<Product> {
        let work = SHOP.query("SELECT id, name, stock FROM product ORDER BY id", params![]);
        let mut work = work.then_send(Event::Products);
        assert!(self.run(&mut work).is_empty());
        match work.events().next().unwrap() {
            Event::Products(Ok(products)) => products,
            event => panic!("{event:?}"),
        }
    }

    fn send(&self) -> Work {
        let server = Server::new("https://api.example.com").bearer("secret");
        self.sender.send(OUTBOX, server, Event::Synced)
    }

    /// Sends and receives until it is done, with the server answering everything.
    fn sync(&self, server: &RefCell<TestServer>) -> (Vec<HttpRequest>, Report) {
        self.finish(self.send(), |request| {
            server.borrow_mut().serve(request).unwrap()
        })
    }

    fn finish(
        &self,
        mut work: Work,
        mut answer: impl FnMut(&HttpRequest) -> HttpResult,
    ) -> (Vec<HttpRequest>, Report) {
        let mut got = Vec::new();
        loop {
            let requests = self.run(&mut work);
            if requests.is_empty() {
                break;
            }
            for mut request in requests {
                got.push(request.operation.clone());
                request.resolve(answer(&request.operation)).unwrap();
            }
        }
        match work.events().collect::<Vec<_>>().as_slice() {
            [Event::Synced(report)] => (got, report.clone()),
            events => panic!("{events:?}"),
        }
    }
}

/// Two phones that both have the rice, with a stock of 5.
fn both_have_rice(server: &RefCell<TestServer>) -> (Phone, Phone) {
    let (ann, bob) = (Phone::default(), Phone::default());
    ann.save(
        PRODUCT
            .insert("rice")
            .set("name", "Red rice")
            .set("stock", 5)
            .save(),
    );
    ann.sync(server);
    bob.sync(server);
    later();
    (ann, bob)
}

fn product(id: &str, name: &str, stock: i64) -> Product {
    (id.into(), name.into(), stock)
}

#[test]
fn a_second_phone_gets_what_the_first_one_changed() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = (Phone::default(), Phone::default());
    ann.save(
        PRODUCT
            .insert("rice")
            .set("name", "Red rice")
            .set("stock", 5)
            .save(),
    );
    ann.save(PRODUCT.insert("tea").set("name", "Butter tea").save());
    let (got, report) = ann.sync(&server);
    assert_eq!(got.len(), 3, "two changes, and one question");
    assert_eq!(got[0].url, "https://api.example.com/changes");
    assert_eq!(
        without_time(&got[0]),
        json!({ "kind": "product", "id": "rice", "fields": { "name": "Red rice", "stock": 5 } })
    );
    assert_eq!(got[2].method, "GET");
    assert_eq!(got[2].url, "https://api.example.com/changes");
    assert_eq!((report.sent, report.received), (2, 2));

    let (_, report) = bob.sync(&server);
    assert_eq!((report.sent, report.received, report.stopped), (0, 2, None));
    let both = [
        product("rice", "Red rice", 5),
        product("tea", "Butter tea", 0),
    ];
    assert_eq!(bob.products(), both);

    // Only what is new comes, also to the phone that made it.
    let (got, report) = ann.sync(&server);
    assert_eq!(report.received, 0);
    assert!(got[0].url.ends_with("/changes?since=2"), "{}", got[0].url);
    bob.save(PRODUCT.update("rice").sql("stock", "stock - 1").save());
    bob.sync(&server);
    let (_, report) = ann.sync(&server);
    assert_eq!(report.received, 1);
    assert_eq!(ann.products()[0], product("rice", "Red rice", 4));
}

#[test]
fn what_one_phone_removes_is_removed_on_the_others() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = (Phone::default(), Phone::default());
    ann.save(PRODUCT.insert("rice").set("name", "Red rice").save());
    ann.sync(&server);
    bob.sync(&server);
    bob.save(PRODUCT.delete("rice"));
    let (got, _) = bob.sync(&server);
    assert_eq!(
        without_time(&got[0]),
        json!({ "kind": "product", "id": "rice", "deleted": true })
    );
    assert_eq!(bob.products(), []);
    assert_eq!(ann.sync(&server).1.received, 1);
    assert_eq!(ann.products(), []);

    // A change to it from a phone that didn't know comes too late.
    ann.save(PRODUCT.insert("rice").set("name", "Rice again").save());
    ann.sync(&server);
    assert_eq!(ann.products(), []);
    assert_eq!(server.borrow().get("product", "rice"), None);
}

#[test]
fn what_the_server_changed_comes_too() {
    let server = RefCell::new(TestServer::default());
    let phone = Phone::default();
    server.borrow_mut().record(
        "product",
        "rice",
        json!({ "name": "Red rice", "stock": 9, "new": 1 }),
    );
    server
        .borrow_mut()
        .record("bill", "b1", json!({ "cents": 500 }));
    let (_, report) = phone.sync(&server);
    // The bill is not a synced table of this app, and `new` is not a column of it.
    assert_eq!(report.received, 1);
    assert_eq!(phone.products(), [product("rice", "Red rice", 9)]);
}

#[test]
fn many_changes_come_in_pages() {
    let server = RefCell::new(TestServer::default().page(2));
    for id in ["a", "b", "c", "d", "e"] {
        server
            .borrow_mut()
            .record("product", id, json!({ "name": id }));
    }
    let phone = Phone::default();
    let (got, report) = phone.sync(&server);
    assert_eq!(report.received, 5);
    let urls: Vec<_> = got.iter().map(|request| request.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://api.example.com/changes",
            "https://api.example.com/changes?since=2",
            "https://api.example.com/changes?since=4",
        ]
    );
    assert_eq!(phone.products().len(), 5);
}

#[test]
fn a_change_of_the_user_in_the_meantime_is_not_lost() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = (Phone::default(), Phone::default());
    ann.save(
        PRODUCT
            .insert("rice")
            .set("name", "Red rice")
            .set("stock", 5)
            .save(),
    );
    ann.sync(&server);
    bob.sync(&server);
    ann.save(PRODUCT.update("rice").set("name", "Rice").save());
    ann.sync(&server);

    // Bob changes the stock while his phone waits for the answer.
    let mut work = bob.send();
    let mut question = bob.run(&mut work).remove(0);
    bob.save(PRODUCT.update("rice").set("stock", 7).save());
    let answer = server.borrow_mut().serve(&question.operation).unwrap();
    question.resolve(answer).unwrap();
    let (got, report) = bob.finish(work, |request| server.borrow_mut().serve(request).unwrap());
    // The stock went to the server, and then he asked again.
    assert_eq!(got.len(), 2);
    assert_eq!((report.sent, report.received), (1, 1));
    assert_eq!(bob.products(), [product("rice", "Rice", 7)]);
    ann.sync(&server);
    assert_eq!(ann.products(), [product("rice", "Rice", 7)]);
}

#[test]
fn nothing_comes_while_jobs_wait() {
    let server = RefCell::new(TestServer::default());
    let phone = Phone::default();
    phone.save(PRODUCT.insert("rice").set("name", "Red rice").save());
    let offline = |_: &HttpRequest| HttpResult::Err(HttpError::Io("offline".into()));
    let (got, report) = phone.finish(phone.send(), offline);
    assert_eq!(got.len(), 1);
    assert_eq!(report.stopped, Some(Stopped::Offline));

    let broken = |_: &HttpRequest| answer(500, "");
    let (_, report) = phone.finish(phone.send(), broken);
    assert_eq!(report.stopped, Some(Stopped::ServerProblem(500)));
    assert_eq!(phone.sync(&server).1.sent, 1);
}

#[test]
fn an_answer_that_is_not_a_list_of_changes_stops() {
    let phone = Phone::default();
    for (status, body, stopped) in [
        (
            200,
            "<html>Sign in to the Wi-Fi</html>",
            Stopped::ServerProblem(200),
        ),
        (404, "", Stopped::ServerProblem(404)),
        (401, "", Stopped::SignedOut),
    ] {
        let (_, report) = phone.finish(phone.send(), |_| answer(status, body));
        assert_eq!(report.stopped, Some(stopped));
    }
    // The next time, it asks for everything again.
    let server = RefCell::new(TestServer::default());
    let (got, _) = phone.sync(&server);
    assert_eq!(got[0].url, "https://api.example.com/changes");
}

#[test]
fn the_rows_and_the_changes_are_saved_together() {
    let phone = Phone::default();
    // There is no row to change, so there is no job either.
    phone.save(PRODUCT.update("rice").set("stock", 1).save());
    // A rule of the table refuses it, and there is no job either.
    let work = SHOP.transaction(PRODUCT.insert("rice").set("stock", 1).save());
    let mut work = work.then_send(Event::Saved);
    assert!(phone.run(&mut work).is_empty());
    let event = work.events().next().unwrap();
    assert!(matches!(
        event,
        Event::Saved(Err(DatabaseError::Constraint(_)))
    ));
    let server = RefCell::new(TestServer::default());
    assert_eq!(phone.sync(&server).1.sent, 0);
}

#[test]
fn two_phones_change_two_fields_and_both_stay() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("name", "Rice").save());
    bob.save(PRODUCT.update("rice").set("stock", 7).save());
    ann.sync(&server);
    bob.sync(&server);
    ann.sync(&server);
    assert_eq!(ann.products(), [product("rice", "Rice", 7)]);
    assert_eq!(bob.products(), [product("rice", "Rice", 7)]);
}

#[test]
fn the_newest_change_of_a_field_wins_also_if_it_comes_first() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    // Ann is offline all day. Bob changes the name after her, and is online.
    ann.save(PRODUCT.update("rice").set("name", "Ann's rice").save());
    later();
    bob.save(PRODUCT.update("rice").set("name", "Bob's rice").save());
    bob.sync(&server);
    let (_, report) = ann.sync(&server);
    assert_eq!((report.sent, report.received), (1, 1));
    assert_eq!(ann.products(), [product("rice", "Bob's rice", 5)]);
    bob.sync(&server);
    assert_eq!(bob.products(), [product("rice", "Bob's rice", 5)]);
}

#[test]
fn changes_made_offline_go_in_their_order() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("name", "Ann's first").save());
    later();
    bob.save(PRODUCT.update("rice").set("name", "Bob's").save());
    bob.sync(&server);
    later();
    ann.save(PRODUCT.update("rice").set("name", "Ann's second").save());
    let (_, report) = ann.sync(&server);
    assert_eq!(report.sent, 2);
    bob.sync(&server);
    assert_eq!(ann.products(), [product("rice", "Ann's second", 5)]);
    assert_eq!(bob.products(), [product("rice", "Ann's second", 5)]);
}

#[test]
fn a_phone_with_its_clock_ahead_does_not_win_later_changes() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    // The clock of Ann's phone is a day ahead.
    let day = 24 * 60 * 60 * 1000;
    ann.save(vec![Statement::new(
        "UPDATE everyrust_replica SET clock = clock + ?",
        params![day],
    )]);
    ann.save(PRODUCT.update("rice").set("name", "Ann's rice").save());
    ann.sync(&server);
    later();
    bob.save(PRODUCT.update("rice").set("name", "Bob's rice").save());
    bob.sync(&server);
    ann.sync(&server);
    assert_eq!(ann.products(), [product("rice", "Bob's rice", 5)]);
}

#[test]
fn a_phone_that_saw_a_change_is_newer_with_its_next_one() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("name", "Ann's rice").save());
    ann.sync(&server);
    // The change of Ann has a time a day ahead of the clock of Bob's phone.
    let ahead = 24 * 60 * 60 * 1000 + now();
    bob.finish(bob.send(), |request| {
        let HttpResult::Ok(mut response) = server.borrow_mut().serve(request).unwrap() else {
            unreachable!()
        };
        let mut feed: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        for change in feed["changes"].as_array_mut().unwrap() {
            change["at"] = ahead.into();
        }
        response.body = feed.to_string().into_bytes();
        HttpResult::Ok(response)
    });
    bob.save(PRODUCT.update("rice").set("name", "Bob's rice").save());
    let (got, _) = bob.sync(&server);
    let body: serde_json::Value = serde_json::from_slice(&got[0].body).unwrap();
    assert_eq!(body["at"], ahead + 1);
}

#[test]
fn a_change_after_a_removal_comes_too_late() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.delete("rice"));
    later();
    // Bob didn't know, and changed it after.
    bob.save(PRODUCT.update("rice").set("stock", 3).save());
    ann.sync(&server);
    let (_, report) = bob.sync(&server);
    assert_eq!((report.sent, report.received), (1, 1));
    assert_eq!(bob.products(), []);
    assert_eq!(server.borrow().get("product", "rice"), None);
}

#[test]
fn an_app_can_merge_in_its_own_way() {
    fn larger_stock(merge: Merge) -> serde_json::Map<String, serde_json::Value> {
        let stock = |fields: &serde_json::Map<_, _>| fields.get("stock").cloned();
        let mut fields = merge.newest;
        if let (Some(stored), Some(sent)) = (stock(merge.stored), stock(merge.sent)) {
            fields.insert("stock".into(), stored.as_i64().max(sent.as_i64()).into());
        }
        fields
    }
    let server = RefCell::new(TestServer::default().merge("product", larger_stock));
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("stock", 9).save());
    ann.sync(&server);
    later();
    bob.save(
        PRODUCT
            .update("rice")
            .set("stock", 2)
            .set("name", "Rice")
            .save(),
    );
    bob.sync(&server);
    assert_eq!(bob.products(), [product("rice", "Rice", 9)]);
}

#[test]
fn the_merge_also_runs_for_what_the_server_changes() {
    fn never_below_zero(merge: Merge) -> serde_json::Map<String, serde_json::Value> {
        let mut fields = merge.newest;
        if fields["stock"].as_i64() < Some(0) {
            fields.insert("stock".into(), 0.into());
        }
        fields
    }
    let server = RefCell::new(TestServer::default().merge("product", never_below_zero));
    let (ann, _) = both_have_rice(&server);
    server
        .borrow_mut()
        .record("product", "rice", json!({ "stock": -2 }));
    ann.sync(&server);
    assert_eq!(ann.products(), [product("rice", "Red rice", 0)]);
}

#[test]
fn a_row_comes_whole_also_if_one_field_changed() {
    let server = RefCell::new(TestServer::default());
    let (ann, bob) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("stock", 4).save());
    ann.sync(&server);
    let mut fields = Vec::new();
    bob.finish(bob.send(), |request| {
        let result = server.borrow_mut().serve(request).unwrap();
        if let HttpResult::Ok(response) = &result {
            let feed: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
            let changes = feed["changes"].as_array().unwrap();
            fields.extend(changes.iter().map(|change| change["fields"].clone()));
        }
        result
    });
    assert_eq!(fields, [json!({ "name": "Red rice", "stock": 4 })]);
}

#[test]
fn a_field_that_the_merge_leaves_out_stays() {
    fn only_the_stock(merge: Merge) -> serde_json::Map<String, serde_json::Value> {
        merge
            .newest
            .into_iter()
            .filter(|(name, _)| name == "stock")
            .collect()
    }
    let server = RefCell::new(TestServer::default().merge("product", only_the_stock));
    let (ann, _) = both_have_rice(&server);
    ann.save(PRODUCT.update("rice").set("stock", 4).save());
    ann.sync(&server);
    // A new phone, which can only take the row if it has the name too.
    let cid = Phone::default();
    let (_, report) = cid.sync(&server);
    assert_eq!(report.stopped, None);
    assert_eq!(cid.products(), [product("rice", "Red rice", 4)]);
}

#[test]
#[should_panic(expected = "favourite is not a column of the synced table product")]
fn a_column_that_is_not_synced_is_a_mistake() {
    let _ = PRODUCT.update("rice").set("favourite", 1);
}

/// The body of a change, after a check that it has the time when the user made it.
fn without_time(request: &HttpRequest) -> serde_json::Value {
    let mut body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    let at = body.as_object_mut().unwrap().remove("at").unwrap();
    assert!(at.as_i64().unwrap() > 1_700_000_000_000, "{at}");
    body
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_millis()).unwrap()
}

/// So that the clock of the next phone is later. Two phones can make a change in the same
/// millisecond, and then the one that reaches the server last wins.
fn later() {
    std::thread::sleep(Duration::from_millis(5));
}

fn answer(status: u16, body: &str) -> HttpResult {
    HttpResult::Ok(HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    })
}
