//! A phone with a real database, and a server that the tests control.

use everyrust_core::Command;
use everyrust_db::testing::TestDatabase;
use everyrust_http::HttpError;
use everyrust_http::protocol::{HttpRequest, HttpResponse, HttpResult};
use everyrust_sync::{Job, Outbox, Report, Sender, Sent, Server, Stopped, Waiting, discard, retry};
use everyrust_ui::{Database, DatabaseError, Statement, UiEffect, params};
use serde_json::json;

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE bill (id TEXT PRIMARY KEY, cents INTEGER NOT NULL, number INTEGER UNIQUE)",
        everyrust_sync::TABLE,
    ],
);
const OUTBOX: Outbox = Outbox::new(SHOP).on_sent(sent);

fn sent(sent: &Sent) -> Vec<Statement> {
    let number: Option<i64> = sent.json();
    let sql = "UPDATE bill SET number = ? WHERE id = ?";
    vec![Statement::new(sql, params![number, sent.about.clone()])]
}

#[derive(Debug, PartialEq)]
enum Event {
    Saved(Result<Vec<u64>, DatabaseError>),
    Jobs(Result<Vec<Waiting>, DatabaseError>),
    Bills(Result<Vec<(String, Option<i64>)>, DatabaseError>),
    Synced(Report),
}

type Work = Command<UiEffect, Event>;

#[derive(Default)]
struct Phone {
    database: TestDatabase,
    sender: Sender,
}

impl Phone {
    /// Answers for the database, and gives the requests that the server has to answer.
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

    fn event(&self, mut work: Work) -> Event {
        assert!(self.run(&mut work).is_empty());
        work.events().next().unwrap()
    }

    fn save(&self, statements: Vec<Statement>) {
        let work = SHOP.transaction(statements).then_send(Event::Saved);
        assert!(matches!(self.event(work), Event::Saved(Ok(_))));
    }

    fn sell(&self, id: &str) {
        self.save(vec![
            Statement::new("INSERT INTO bill (id, cents) VALUES (?, 5)", params![id]),
            Job::post("/bills")
                .about(id)
                .json(json!({ "id": id }))
                .save(),
        ]);
    }

    fn jobs(&self) -> Vec<Waiting> {
        match self.event(OUTBOX.jobs(Event::Jobs)) {
            Event::Jobs(Ok(jobs)) => jobs,
            event => panic!("{event:?}"),
        }
    }

    fn bills(&self) -> Vec<(String, Option<i64>)> {
        let work = SHOP.query("SELECT id, number FROM bill ORDER BY rowid", params![]);
        match self.event(work.then_send(Event::Bills)) {
            Event::Bills(Ok(bills)) => bills,
            event => panic!("{event:?}"),
        }
    }

    fn send(&self) -> Work {
        self.sender.send(OUTBOX, server(), Event::Synced)
    }

    /// Sends everything to a server that gives these answers, and gives what it got.
    fn sync(&self, answers: Vec<HttpResult>) -> (Vec<HttpRequest>, Report) {
        self.finish(self.send(), answers)
    }

    fn finish(&self, mut work: Work, answers: Vec<HttpResult>) -> (Vec<HttpRequest>, Report) {
        let mut got = Vec::new();
        for answer in answers {
            let mut requests = self.run(&mut work);
            assert_eq!(requests.len(), 1, "one job at a time");
            let mut request = requests.remove(0);
            got.push(request.operation.clone());
            request.resolve(answer).unwrap();
        }
        assert!(self.run(&mut work).is_empty(), "an answer is missing");
        let events: Vec<_> = work.events().collect();
        match <[Event; 1]>::try_from(events) {
            Ok([Event::Synced(report)]) => (got, report),
            events => panic!("{events:?}"),
        }
    }
}

fn server() -> Server {
    Server::new("https://api.example.com/").bearer("secret")
}

fn answer(status: u16, body: &str) -> HttpResult {
    HttpResult::Ok(HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    })
}

fn no_connection() -> HttpResult {
    HttpResult::Err(HttpError::Io("offline".into()))
}

fn header<'a>(request: &'a HttpRequest, name: &str) -> Option<&'a str> {
    let header = request.headers.iter().find(|header| header.name == name);
    header.map(|header| header.value.as_str())
}

fn bodies(requests: &[HttpRequest]) -> Vec<&str> {
    let bodies = requests.iter();
    bodies
        .map(|r| std::str::from_utf8(&r.body).unwrap())
        .collect()
}

#[test]
fn jobs_are_sent_in_their_order_and_the_answers_are_kept() {
    let phone = Phone::default();
    phone.sell("a");
    phone.sell("b");
    let (got, report) = phone.sync(vec![answer(201, "7"), answer(200, "8")]);
    assert_eq!(bodies(&got), [r#"{"id":"a"}"#, r#"{"id":"b"}"#]);
    assert_eq!(got[0].method, "POST");
    assert_eq!(got[0].url, "https://api.example.com/bills");
    assert_eq!(header(&got[0], "Authorization"), Some("Bearer secret"));
    assert_eq!(header(&got[0], "Content-Type"), Some("application/json"));
    assert_ne!(
        header(&got[0], "Idempotency-Key"),
        header(&got[1], "Idempotency-Key")
    );
    let expected = Report {
        sent: 2,
        ..Report::default()
    };
    assert_eq!(report, expected);
    assert_eq!(
        phone.bills(),
        [("a".into(), Some(7)), ("b".into(), Some(8))]
    );
    assert_eq!(phone.jobs(), []);
    // There is nothing left to send.
    assert_eq!(phone.sync(vec![]), (vec![], Report::default()));
}

#[test]
fn a_job_waits_with_the_same_key_until_the_server_answers() {
    let phone = Phone::default();
    phone.sell("a");
    phone.sell("b");
    let mut keys = Vec::new();
    for (result, stopped) in [
        (no_connection(), Stopped::Offline),
        (HttpResult::Err(HttpError::Timeout), Stopped::Offline),
        (answer(401, ""), Stopped::SignedOut),
        (answer(429, ""), Stopped::ServerProblem(429)),
        (answer(503, ""), Stopped::ServerProblem(503)),
        (answer(302, ""), Stopped::ServerProblem(302)),
    ] {
        let (got, report) = phone.sync(vec![result]);
        assert_eq!(report.stopped, Some(stopped));
        assert_eq!((report.sent, report.refused), (0, 0));
        keys.push(header(&got[0], "Idempotency-Key").unwrap().to_owned());
    }
    assert_eq!(phone.jobs().len(), 2);
    assert!(keys.iter().all(|key| *key == phone.jobs()[0].key));
}

#[test]
fn a_refused_job_stays_and_does_not_stop_the_others() {
    let phone = Phone::default();
    phone.sell("a");
    phone.sell("b");
    let (_, report) = phone.sync(vec![answer(422, "not sold any more"), answer(201, "8")]);
    let expected = Report {
        sent: 1,
        refused: 1,
        stopped: None,
        ..Report::default()
    };
    assert_eq!(report, expected);
    let jobs = phone.jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].about.as_deref(), Some("a"));
    assert_eq!(jobs[0].status, Some(422));
    assert_eq!(jobs[0].error.as_deref(), Some("not sold any more"));
    // It is not tried again by itself.
    assert_eq!(phone.sync(vec![]).1, Report::default());

    phone.save(vec![retry(&jobs[0].key)]);
    let (got, _) = phone.sync(vec![answer(422, "still not")]);
    assert_eq!(header(&got[0], "Idempotency-Key"), Some(&*jobs[0].key));
    phone.save(vec![discard(&jobs[0].key)]);
    assert_eq!(phone.jobs(), []);
}

#[test]
fn a_second_send_waits_for_the_first_and_uses_the_new_token() {
    let phone = Phone::default();
    phone.sell("a");
    let mut first = phone.send();
    let mut request = phone.run(&mut first).remove(0);

    // The user signs in again while the first is still busy.
    let new = Server::new("https://api.example.com").bearer("new");
    let mut second = phone.sender.send(OUTBOX, new, Event::Synced);
    assert!(phone.run(&mut second).is_empty());
    assert!(second.is_done());

    request.resolve(answer(401, "")).unwrap();
    let (got, report) = phone.finish(first, vec![answer(201, "1")]);
    assert_eq!(header(&got[0], "Authorization"), Some("Bearer new"));
    assert_eq!((report.sent, report.stopped), (1, None));
}

#[test]
fn a_job_that_is_added_in_the_meantime_is_sent_too() {
    let phone = Phone::default();
    phone.sell("a");
    let mut work = phone.send();
    let mut request = phone.run(&mut work).remove(0);
    phone.sell("b");
    request.resolve(answer(201, "1")).unwrap();
    let (got, report) = phone.finish(work, vec![answer(201, "2")]);
    assert_eq!(bodies(&got), [r#"{"id":"b"}"#]);
    assert_eq!(report.sent, 2);
}

#[test]
fn a_dropped_command_does_not_block_the_next_one() {
    let phone = Phone::default();
    phone.sell("a");
    let mut work = phone.send();
    phone.run(&mut work);
    drop(work);
    assert_eq!(phone.sync(vec![answer(201, "1")]).1.sent, 1);
}

#[test]
fn a_job_stays_if_its_answer_can_not_be_saved() {
    let phone = Phone::default();
    phone.sell("a");
    phone.sell("b");
    // Both get the same number, which the table does not allow.
    let (_, report) = phone.sync(vec![answer(201, "1"), answer(201, "1")]);
    assert_eq!(report.sent, 1);
    assert!(matches!(
        report.stopped,
        Some(Stopped::Database(DatabaseError::Constraint(_)))
    ));
    assert_eq!(phone.jobs().len(), 1);
}

#[test]
fn only_the_jobs_of_the_signed_in_account_are_sent() {
    let phone = Phone::default();
    let job = |account: &str| Job::delete(format!("/{account}")).account(account).save();
    phone.save(vec![job("ann"), job("bob"), Job::delete("/nobody").save()]);
    let work = |server| phone.sender.send(OUTBOX, server, Event::Synced);

    let (got, _) = phone.finish(work(server().account("bob")), vec![answer(204, "")]);
    assert_eq!(got[0].url, "https://api.example.com/bob");
    assert_eq!(bodies(&got), [""]);
    assert_eq!(header(&got[0], "Content-Type"), None);
    let (got, _) = phone.finish(work(server()), vec![answer(204, "")]);
    assert_eq!(got[0].url, "https://api.example.com/nobody");
    assert_eq!(phone.jobs()[0].account.as_deref(), Some("ann"));
}

#[test]
fn a_job_can_be_made_from_rows() {
    let phone = Phone::default();
    phone.save(vec![
        Statement::new(
            "INSERT INTO bill (id, cents) VALUES ('a', 5), ('b', 6), ('c', 7)",
            params![],
        ),
        Job::put("/bills").save_rows(
            "SELECT id, json_object('id', id, 'cents', cents) FROM bill WHERE cents > ? -- not all",
            params![5],
        ),
    ]);
    let (got, _) = phone.sync(vec![answer(200, "1"), answer(200, "2")]);
    assert_eq!(
        bodies(&got),
        [r#"{"id":"b","cents":6}"#, r#"{"id":"c","cents":7}"#]
    );
    assert_eq!(phone.jobs(), []);
}

#[test]
fn a_path_can_not_choose_another_server() {
    let phone = Phone::default();
    for path in ["@example.org/x", ".example.org/x", "//example.org/x"] {
        phone.save(vec![Job::post(path).save()]);
    }
    let (got, _) = phone.sync(vec![answer(200, ""), answer(200, ""), answer(200, "")]);
    for request in got {
        assert!(request.url.starts_with("https://api.example.com/"));
    }
}

#[test]
fn logs_have_no_data() {
    let job = Job::post("/bills").about("Tashi").json(json!("Tashi"));
    let log = format!("{job:?} {:?} {:?}", server(), job.clone().save());
    assert!(!log.contains("Tashi") && !log.contains("secret"), "{log}");
}
