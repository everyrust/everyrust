//! The part of a server for [`Synced`](crate::Synced) tables, in memory: for the tests of an app,
//! and for a small server to try it. A real server keeps this in its database, such as
//! [`everyrust_api`](https://github.com/everyrust/everyrust_api) does.

use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use everyrust_http::protocol::{HttpRequest, HttpResponse, HttpResult};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// The rows of all devices, and what changed when.
///
/// The newest change of each field wins, by the time on the device that made it. A time after
/// the time of the server counts as the time of the server. A removed row stays removed, also if
/// a change to it was made later. Each row in `GET /changes` has all of its fields, also those
/// that didn't change.
///
/// ```
/// # use everyrust_sync::testing::TestServer;
/// let mut server = TestServer::default();
/// server.record("bill", "b1", serde_json::json!({ "cents": 500 }));
/// // In the test of an app, it answers what `Sender::send` asks.
/// ```
#[derive(Debug, Default)]
pub struct TestServer {
    /// Ordered by their version, the oldest first.
    rows: Vec<Row>,
    version: u64,
    /// The answer to each `Idempotency-Key`.
    answers: HashMap<String, Vec<u8>>,
    page: Option<usize>,
    merges: Vec<(String, MergeFn)>,
}

#[derive(Debug, Clone)]
struct Row {
    kind: String,
    id: String,
    fields: Map<String, Value>,
    /// The time of the newest change of each field.
    times: HashMap<String, i64>,
    deleted: bool,
    version: u64,
}

/// What a device sends.
#[derive(Deserialize)]
struct Sent {
    kind: String,
    id: String,
    #[serde(default)]
    fields: Map<String, Value>,
    #[serde(default)]
    deleted: bool,
    /// When the user made the change, in milliseconds since 1970.
    at: Option<i64>,
}

type MergeFn = fn(Merge) -> Map<String, Value>;

/// A change of a device to a row, for [`TestServer::merge`].
#[derive(Debug)]
pub struct Merge<'a> {
    pub id: &'a str,
    /// The fields of the row before. None for a new row.
    pub stored: &'a Map<String, Value>,
    /// The fields that the device changed.
    pub sent: &'a Map<String, Value>,
    /// The row after, with the newest change of each field.
    pub newest: Map<String, Value>,
}

const PAGE: usize = 500;

impl TestServer {
    /// Gives at most `rows` in one answer, so that a test sees several pages.
    #[must_use]
    pub fn page(mut self, rows: usize) -> Self {
        self.page = Some(rows.max(1));
        self
    }

    /// Merges the changes to rows of this `kind` with `merge` instead. It gives the fields of the
    /// row after the change, for example the larger of two numbers. A field that it leaves out
    /// keeps the value of `newest`.
    ///
    /// The merge runs only here, on the server. The devices take what it gives.
    #[must_use]
    pub fn merge(mut self, kind: &str, merge: fn(Merge) -> Map<String, Value>) -> Self {
        self.merges.push((kind.to_owned(), merge));
        self
    }

    /// Answers `GET /changes` and `POST /changes`, and `None` for other paths.
    pub fn serve(&mut self, request: &HttpRequest) -> Option<HttpResult> {
        let after_host = request.url.split_once("://")?.1.split_once('/')?.1;
        let (path, query) = after_host
            .split_once('?')
            .map_or((after_host, None), |(path, query)| (path, Some(query)));
        if path != "changes" {
            return None;
        }
        let since = query.and_then(|query| query.strip_prefix("since="));
        let key = request.headers.iter().find(|h| h.name == "Idempotency-Key");
        let (status, body) = match request.method.as_str() {
            "GET" => match self.changes(since) {
                Ok(body) => (200, body),
                Err(error) => (400, error.into_bytes()),
            },
            "POST" => match key.map(|key| key.value.clone()) {
                Some(key) if self.answers.contains_key(&key) => (200, self.answers[&key].clone()),
                key => match self.change(&request.body) {
                    Ok(body) => {
                        if let Some(key) = key {
                            self.answers.insert(key, body.clone());
                        }
                        (200, body)
                    }
                    Err(error) => (422, error.into_bytes()),
                },
            },
            _ => (405, Vec::new()),
        };
        Some(HttpResult::Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body,
        }))
    }

    /// Takes a change of a device, and gives the row as it is now.
    ///
    /// # Errors
    ///
    /// If it is not a change.
    pub fn change(&mut self, body: &[u8]) -> Result<Vec<u8>, String> {
        let sent: Sent = serde_json::from_slice(body).map_err(|error| error.to_string())?;
        let now = now();
        // A device with its clock ahead would otherwise win each conflict until then.
        let at = sent.at.map_or(now, |at| at.min(now));
        let row = if sent.deleted {
            self.delete(&sent.kind, &sent.id)
        } else {
            self.apply(&sent.kind, &sent.id, &sent.fields, at)
        };
        Ok(row.to_string().into_bytes())
    }

    /// Changes these fields of a row, as the server itself does it, for example for a number that
    /// only it can give. It has the time of the server, and the merge of its kind runs too.
    /// `fields` is a JSON object. Gives the row as JSON.
    pub fn record(&mut self, kind: &str, id: &str, fields: Value) -> Value {
        let fields = match fields {
            Value::Object(fields) => fields,
            _ => Map::new(),
        };
        self.apply(kind, id, &fields, now())
    }

    fn apply(&mut self, kind: &str, id: &str, sent: &Map<String, Value>, at: i64) -> Value {
        let mut row = self.take(kind, id);
        if !row.deleted {
            let mut newest = row.fields.clone();
            for (name, value) in sent {
                // The later one wins if both have the same time.
                if row.times.get(name).is_none_or(|time| *time <= at) {
                    newest.insert(name.clone(), value.clone());
                }
            }
            let merge = self.merges.iter().find(|(name, _)| name == kind);
            let fields = match merge {
                Some((_, merge)) => {
                    // A field that the merge leaves out keeps its newest value. The row stays
                    // whole, so that a device can always take it.
                    let mut fields = newest.clone();
                    fields.extend(merge(Merge {
                        id,
                        stored: &row.fields,
                        sent,
                        newest,
                    }));
                    fields
                }
                None => newest,
            };
            for name in sent.keys() {
                let time = row.times.entry(name.clone()).or_default();
                *time = (*time).max(at);
            }
            row.fields = fields;
        }
        self.put(row)
    }

    /// Removes a row. Its id stays removed: changes to it come too late.
    pub fn delete(&mut self, kind: &str, id: &str) -> Value {
        let mut row = self.take(kind, id);
        row.fields.clear();
        row.deleted = true;
        self.put(row)
    }

    /// The fields of a row, if it is there.
    #[must_use]
    pub fn get(&self, kind: &str, id: &str) -> Option<&Map<String, Value>> {
        let row = self
            .rows
            .iter()
            .find(|row| row.kind == kind && row.id == id);
        row.filter(|row| !row.deleted).map(|row| &row.fields)
    }

    /// The answer to `GET /changes?since=…`: the newest state of each row that changed, with all
    /// of its fields.
    ///
    /// # Errors
    ///
    /// If the cursor is not one of this server.
    pub fn changes(&self, since: Option<&str>) -> Result<Vec<u8>, String> {
        let since = since.map_or(Ok(0), str::parse::<u64>);
        let since = since.map_err(|_| "this cursor is not one of the server".to_owned())?;
        let page = self.page.unwrap_or(PAGE);
        let new: Vec<&Row> = self.rows.iter().filter(|row| row.version > since).collect();
        let more = new.len() > page;
        let new = &new[..new.len().min(page)];
        let cursor = new.last().map_or(since, |row| row.version);
        let changes: Vec<Value> = new.iter().map(|row| json(row)).collect();
        let feed = json!({ "changes": changes, "cursor": cursor.to_string(), "more": more });
        Ok(feed.to_string().into_bytes())
    }

    fn take(&mut self, kind: &str, id: &str) -> Row {
        let at = self
            .rows
            .iter()
            .position(|row| row.kind == kind && row.id == id);
        at.map_or_else(
            || Row {
                kind: kind.to_owned(),
                id: id.to_owned(),
                fields: Map::new(),
                times: HashMap::new(),
                deleted: false,
                version: 0,
            },
            |at| self.rows.remove(at),
        )
    }

    /// Even a change that changed nothing is new, so that the device that sent it gets the row
    /// as it is.
    fn put(&mut self, mut row: Row) -> Value {
        self.version += 1;
        row.version = self.version;
        let answer = json(&row);
        self.rows.push(row);
        answer
    }
}

fn json(row: &Row) -> Value {
    let at = row.times.values().max().copied().unwrap_or_default();
    json!({
        "kind": row.kind, "id": row.id, "fields": row.fields, "deleted": row.deleted, "at": at
    })
}

/// Milliseconds since 1970.
fn now() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}
