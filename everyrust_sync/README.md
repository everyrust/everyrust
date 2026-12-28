# Sync

Sends what the user did without a connection, as soon as there is one, and brings what the others
changed. What waits is in the SQLite database of the app ([`everyrust_db`](../everyrust_db)), so it
is still there after a restart.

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

For `Synced` tables, the server also has:

- `POST /changes` with `{ "kind", "id", "fields": { … }, "at" }`, or `"deleted": true` in place of
  the fields. `at` is the time of the change, in milliseconds since 1970. It keeps the time of
  each field, and takes a field only from a change that is as new or newer. A removal has no time,
  because nothing comes after it.
- `GET /changes?since=…`, which gives `{ "changes": [ … ], "cursor", "more" }`. Each change is
  the newest state of a row, with `kind`, `id`, `fields`, `deleted` and `at`, the time of its
  newest field. `fields` has all fields of the row that the server has, also those that didn't
  change. Without `since`, it gives all rows. The device doesn't look into the cursor.

## Tables on every device

A `Synced` table is on the server and on each device of the user. Change its rows with `insert`,
`update` and `delete`, which also put the change into the outbox. With `Outbox::receive`, a sync
then also brings what the others changed, and what they removed.

```rust
use everyrust_sync::{Outbox, Synced};
use everyrust_ui::{Database, Statement};

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE product (id TEXT PRIMARY KEY, name TEXT NOT NULL, stock INTEGER NOT NULL)",
        everyrust_sync::TABLE,
        everyrust_sync::REPLICA,
    ],
);
const PRODUCT: Synced = Synced::new("product", &["name", "stock"]);
const OUTBOX: Outbox = Outbox::new(SHOP).receive(&[PRODUCT]);

/// Put these into one transaction with the bill.
fn sell_one(id: &str) -> Vec<Statement> {
    PRODUCT.update(id).sql("stock", "stock - 1").save()
}
```

The jobs that wait always go first. Only then does the device ask for the changes of the others,
so a change of the user is never overwritten before the server has it. `Report::received` says
how many rows came.

### When two devices changed the same row

The server decides, and the devices get its answer:

- **The newest change of each field wins.** If Ann changed the name and Bob the stock, both stay.
  If both changed the name, the one that Bob made later wins, even if Ann was offline and her
  change comes later.
- **"Newest" is the time on the device** when the user made the change, in milliseconds. A device
  that got a change is always newer with its next one, even if its clock is behind. The server
  counts a time after its own as its own, so that a phone with a wrong clock doesn't win each
  conflict for a day.
- **A removed row stays removed.** A change to it is dropped, also if it was made after the
  removal. So the user never sees a row come back that they removed. To bring it back, make a new
  row with a new id.
- **An app can merge in its own way** for a kind of rows, such as keeping the larger of two
  numbers. The merge runs only on the server, also for the changes of the server itself. The
  devices take the row that it gives, and don't merge.

### Counters

Two devices that both do `stock - 1` without a connection lose one step. The server gets the new
value, and not the step, so the newest one wins. For a number that several devices count, keep
each step as its own row, such as a table `stock_move` with `product` and `change`, and add them
up with `SUM`. Rows that are only added never conflict. Where it fits, a merge of the app can help
too, such as keeping the larger of two numbers.

## Try it without a server

The feature `testing` has `TestServer`, a server in memory for `Synced` tables. A test gives it
the requests of `Sender::send`, and gets the answers. `TestServer::merge` takes a merge of the
app. It behaves like the server of [`everyrust_api`](https://github.com/everyrust/everyrust_api).

## Good to know

- **Several users on one device:** give each job the id of its user with `Job::account`, and the
  same to `Server::account`. Otherwise the next user sends the jobs of the last one.
- **Only while the app runs.** The platforms can stop an app in the background, and then the
  jobs wait until it is open again, or until
  [`everyrust_background`](../everyrust_background/README.md#with-everyrust_sync) gives it time.
- **No timer.** If only the server had a problem, the jobs go with the next call of `send`. A
  button "Send now" is a good idea.
- **Load the new data after `Event::Synced`.** Rows that came from the server are in the
  database then.
- **Every column that a `NOT NULL` has needs a value in `insert`.** The server sends whole rows,
  but only with the fields that it got. A row without such a value is refused, and the report says
  `Stopped::Database`.
- **Browsers** have no database yet, so the report says `Stopped::Database` there.
- The outbox is not encrypted, like the rest of the database. Don't put secrets into a job. The
  token is not in it.
