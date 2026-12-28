//! Brings what the others changed into the tables of the app.

use everyrust_db::{Statement, Value, params};
use serde::Deserialize;
use serde_json::Map;

use crate::Synced;

/// What the server answers to `GET /changes?since=…`.
#[derive(Deserialize)]
pub struct Feed {
    pub changes: Vec<Received>,
    /// For the next time. The app doesn't look into it.
    pub cursor: String,
    /// There are more changes after these.
    #[serde(default)]
    pub more: bool,
}

/// The newest state of one row.
#[derive(Deserialize)]
pub struct Received {
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub fields: Map<String, serde_json::Value>,
    #[serde(default)]
    pub deleted: bool,
    /// The time of its newest change, in milliseconds since 1970.
    #[serde(default)]
    pub at: i64,
}

/// What the device knows before it asks.
#[derive(Deserialize)]
pub struct Known {
    pub cursor: Option<String>,
    /// The last job that the outbox ever had. Each change of the user makes a new one.
    pub last_job: Option<i64>,
    /// Jobs that wait. The server has to get them first.
    pub waiting: u32,
}

pub const KNOWN: &str = "SELECT
    (SELECT cursor FROM everyrust_replica WHERE account = coalesce(?1, '')) AS cursor,
    (SELECT seq FROM sqlite_sequence WHERE name = 'everyrust_outbox') AS last_job,
    (SELECT count(*) FROM everyrust_outbox WHERE status IS NULL AND account IS ?1) AS waiting";

/// Each statement does nothing if the user changed something since `known`. The app then sends
/// that first, and asks again.
const UNCHANGED: &str = "(SELECT seq FROM sqlite_sequence WHERE name = 'everyrust_outbox') IS ?";

/// The statements that bring the feed into the tables, and the number of rows that they change.
/// The last one keeps the cursor.
pub fn statements(
    feed: &Feed,
    tables: &[Synced],
    account: Option<&str>,
    known: &Known,
) -> (Vec<Statement>, u32) {
    let last_job = Value::from(known.last_job);
    let mut statements = Vec::new();
    let mut count = 0;
    for change in &feed.changes {
        let Some(synced) = tables.iter().find(|synced| synced.table == change.kind) else {
            // From a newer version of the app.
            continue;
        };
        count += 1;
        let table = synced.table;
        if change.deleted {
            statements.push(Statement::new(
                format!("DELETE FROM \"{table}\" WHERE id = ? AND {UNCHANGED}"),
                params![change.id.as_str(), last_job.clone()],
            ));
            continue;
        }
        let fields: Vec<(&str, Value)> = change
            .fields
            .iter()
            .filter(|(name, _)| synced.has(name))
            .map(|(name, value)| (name.as_str(), value_of(value)))
            .collect();
        let names: String = fields
            .iter()
            .fold(String::new(), |all, (name, _)| all + ", \"" + name + "\"");
        let marks = ", ?".repeat(fields.len());
        let update = if fields.is_empty() {
            "NOTHING".to_owned()
        } else {
            let set = fields
                .iter()
                .map(|(name, _)| format!("\"{name}\" = excluded.\"{name}\""));
            format!("UPDATE SET {}", set.collect::<Vec<_>>().join(", "))
        };
        let mut values = params![change.id.as_str()];
        values.extend(fields.into_iter().map(|(_, value)| value));
        values.push(last_job.clone());
        statements.push(Statement::new(
            format!(
                "INSERT INTO \"{table}\" (id{names}) SELECT ?{marks} WHERE {UNCHANGED}
                ON CONFLICT (id) DO {update}"
            ),
            values,
        ));
    }
    // The next change of the user is newer than all that the device saw, even if its clock is
    // behind.
    let newest = feed.changes.iter().map(|change| change.at).max();
    statements.push(Statement::new(
        format!(
            "INSERT INTO everyrust_replica (account, cursor, clock)
            SELECT coalesce(?, ''), ?, coalesce(?, 0)
            WHERE {UNCHANGED}
            ON CONFLICT (account) DO UPDATE SET cursor = excluded.cursor,
                clock = max(clock, excluded.clock)"
        ),
        params![account, feed.cursor.as_str(), newest, last_job],
    ));
    (statements, count)
}

/// JSON as a value of a column. A list or an object stays JSON, as text.
fn value_of(json: &serde_json::Value) -> Value {
    match json {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(value) => (*value).into(),
        serde_json::Value::Number(number) => number.as_i64().map_or_else(
            || number.as_f64().map_or(Value::Null, Value::from),
            Value::Integer,
        ),
        serde_json::Value::String(text) => text.as_str().into(),
        other => other.to_string().into(),
    }
}

/// A cursor in a URL, with only the characters that need no encoding.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
