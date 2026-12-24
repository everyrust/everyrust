//! Keeps answers of the API for a while, so that a screen can show them at once and without a
//! connection. Like `storage`, it is not encrypted.
//!
//! ```ignore
//! // In `data.rs`. CacheRead(Option<Vec<Task>>), CacheWritten(Result<(), StorageError>)
//! cache::load("tasks", 10, Event::CacheRead)
//! cache::save("tasks", &tasks, Event::CacheWritten)
//! ```

use everyrust_core::Command;
use everyrust_ui::{Date, Now, Time, prelude::*};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::storage::StorageError;

#[derive(Serialize, Deserialize)]
struct Entry<T> {
    date: Date,
    time: Time,
    value: T,
}

/// Loads a value that is not older than `minutes`. Otherwise, or if it can't be read, it is
/// `None`.
pub fn load<T, Event>(
    key: &str,
    minutes: i32,
    done: impl FnOnce(Option<T>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: DeserializeOwned + Send + 'static,
    Event: Send + 'static,
{
    Storage::get(name(key))
        .then_request(|saved| Clock::now().map(|now| (saved, now)))
        .then_send(move |(saved, now)| {
            let entry = saved.ok().flatten().and_then(|bytes| {
                serde_json::from_slice::<Entry<T>>(&bytes)
                    .map_err(StorageError::from)
                    .ok()
            });
            let fresh = entry.filter(|entry| (0..=minutes).contains(&age(entry, now)));
            done(fresh.map(|entry| entry.value))
        })
}

/// Replaces the value.
pub fn save<T, Event>(
    key: &str,
    value: &T,
    done: impl FnOnce(Result<(), StorageError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: Serialize,
    Event: Send + 'static,
{
    let key = name(key);
    let value = match serde_json::to_value(value) {
        Ok(value) => value,
        Err(error) => return Command::event(done(Err(error.into()))),
    };
    Clock::now()
        .then_request(move |Now { date, time }| {
            let entry = serde_json::json!({ "date": date, "time": time, "value": value });
            Storage::set(key, entry.to_string().into_bytes())
        })
        .then_send(|saved| done(saved.map(|_| ()).map_err(Into::into)))
}

/// Forgets the value, such as when the user signs out.
pub fn remove<Event: Send + 'static>(
    key: &str,
    done: impl FnOnce(Result<(), StorageError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event> {
    Storage::delete(name(key)).then_send(|removed| done(removed.map(|_| ()).map_err(Into::into)))
}

/// So that a cached value never replaces a saved one.
fn name(key: &str) -> String {
    format!("cache/{key}")
}

/// In minutes. It is less than 0 if the user has changed the clock or the time zone.
fn age<T>(entry: &Entry<T>, now: Now) -> i32 {
    let minutes = |time: Time| i32::from(time.hour()) * 60 + i32::from(time.minute());
    entry.date.days_until(now.date) * 24 * 60 + minutes(now.time) - minutes(entry.time)
}
