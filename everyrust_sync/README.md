# Sync

Sends what the user did without a connection, as soon as there is one. What waits is in the SQLite
database of the app ([`everyrust_db`](../everyrust_db)), so it is still there after a restart.

```rust
use everyrust_core::Command;
use everyrust_sync::{Job, Outbox, Report, Sender, Sent, Server};
use everyrust_ui::{Database, DatabaseError, Statement, UiEffect, params};
use serde_json::json;

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE bill (id TEXT PRIMARY KEY, cents INTEGER NOT NULL, number INTEGER)",
        everyrust_sync::TABLE,
    ],
);

const OUTBOX: Outbox = Outbox::new(SHOP).on_sent(sent);

enum Event {
    Sold(Result<Vec<u64>, DatabaseError>),
    Synced(Report),
}

/// The bill and its job are saved together, or not at all.
fn sell(id: &str, cents: i64) -> Command<UiEffect, Event> {
    SHOP.transaction([
        Statement::new("INSERT INTO bill (id, cents) VALUES (?, ?)", params![id, cents]),
        Job::post("/bills").about(id).json(json!({ "id": id, "cents": cents })).save(),
    ])
    .then_send(Event::Sold)
}

/// Keeps what the server says about a bill.
fn sent(sent: &Sent) -> Vec<Statement> {
    #[derive(serde::Deserialize)]
    struct Answer {
        number: i64,
    }
    let Some(Answer { number }) = sent.json() else {
        return Vec::new();
    };
    let sql = "UPDATE bill SET number = ? WHERE id = ?";
    vec![Statement::new(sql, params![number, sent.about.clone()])]
}

#[derive(Default)]
struct Model {
    sender: Sender,
    token: String,
}

fn sync(model: &Model) -> Command<UiEffect, Event> {
    let server = Server::new("https://api.example.com").bearer(&model.token);
    model.sender.send(OUTBOX, server, Event::Synced)
}
```

Call `sync` whenever a job could get through. `everyrust_ui` has an event for each of these:

```rust,ignore
everyrust_ui::export_app!(
    Shop, start = Event::Started, phase = Event::PhaseChanged, online = Event::OnlineChanged
);

// In `update`:
Event::Started
| Event::Sold(Ok(_))
| Event::OnlineChanged(true)
| Event::PhaseChanged(Phase::Foreground) => sync(model),
```

## What happens to a job

| The server | The job |
| --- | --- |
| Answers with 2xx | Is gone from the outbox, together with the statements of `on_sent` |
| Can't be reached, or answers with 401, 408, 425, 429, 3xx or 5xx | Waits. The jobs after it wait too, so the order stays |
| Answers with another 4xx | Was refused. It stays with the `status` and `error`, and the next job is sent |

Nothing tries a refused job again by itself. Show it to the user with `Outbox::jobs`, and then do
`everyrust_sync::retry` or `everyrust_sync::discard` with its key.

To show what waits, join the table: a bill is sent if no row of `everyrust_outbox` is `about` it.

## What the server has to do

An answer can get lost, and then the server gets the same job **again**. Each job has a random
`Idempotency-Key` header that stays the same. The server has to:

1. Do the work and remember the key in one transaction.
2. For a key that it has already, give the first answer again and do nothing.
3. Remember a key only if it did the work, so that a refused job can be tried again.

Without this, a bill can be there twice.

## Good to know

- **Several users on one device:** give each job the id of its user with `Job::account`, and the
  same to `Server::account`. Otherwise the next user sends the jobs of the last one.
- **Only while the app is open.** The platforms can stop an app in the background, and then the
  jobs wait until it is open again.
- **No timer.** If only the server had a problem, the jobs go with the next call of `send`. A
  button "Send now" is a good idea.
- **One direction.** It doesn't get what others changed on the server, and it doesn't settle
  conflicts. Load the new data after `Event::Synced`.
- **Browsers** have no database yet, so the report says `Stopped::Database` there.
- The outbox is not encrypted, like the rest of the database. Don't put secrets into a job. The
  token is not in it.
