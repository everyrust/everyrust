//! What crosses the boundary when an app uses HTTP, storage, a database, the clock or short
//! messages.
//!
//! The native side does the work and answers with the id of the request. It has
//! only a few simple operations, and everything else is done here.

use std::collections::HashMap;

use base64::{Engine, prelude::BASE64_STANDARD};
use everyrust_core::Request;
use everyrust_db::{DatabaseError, DatabaseOperation, Rows, Statement};
use everyrust_http::{
    HttpError,
    protocol::{HttpHeader, HttpRequest, HttpResponse, HttpResult},
};
use everyrust_kv::{KeyValueError, KeyValueOperation, KeyValueResponse, KeyValueResult};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::plugin::{PluginError, PluginOperation};
use crate::{
    ClockOperation, Date, MessageOperation, Now, SecureStorageError, SecureStorageOperation, Time,
    UiEffect,
};

/// Bytes that are a base64 string in JSON.
#[derive(Debug, Clone)]
pub struct Bytes(pub Vec<u8>);

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        BASE64_STANDARD
            .decode(text)
            .map(Self)
            .map_err(D::Error::custom)
    }
}

/// Work for the native side.
#[derive(Serialize)]
pub struct EffectRequest {
    pub id: u64,
    pub effect: Effect,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Effect {
    Http {
        method: String,
        url: String,
        headers: Vec<HttpHeader>,
        body: Bytes,
    },
    /// Answered with the value.
    StorageRead { key: String },
    /// Answered with the previous value.
    StorageWrite { key: String, value: Bytes },
    /// Answered with the previous value.
    StorageDelete { key: String },
    /// Answered with all keys, in any order.
    StorageKeys,
    /// Answered with the value.
    SecureRead { key: String },
    /// Answered with no value.
    SecureWrite { key: String, value: Bytes },
    /// Answered with no value.
    SecureDelete { key: String },
    /// Does the migrations that this database has not done yet, and then all statements or none.
    /// Answered with one result for each statement.
    Database {
        name: &'static str,
        migrations: &'static [&'static str],
        statements: Vec<Statement>,
    },
    /// Answered with the date and time where the user is.
    Now,
    /// Shown for a few seconds. Answered when it is gone.
    Message {
        text: String,
        action: Option<String>,
    },
    /// Answered with what the plugin says. Both are JSON.
    Plugin {
        name: String,
        input: String,
        #[cfg(target_arch = "wasm32")]
        #[serde(skip)]
        run: crate::plugin::Run,
    },
}

#[cfg(target_arch = "wasm32")]
impl Effect {
    pub fn is_storage(&self) -> bool {
        matches!(
            self,
            Self::StorageRead { .. }
                | Self::StorageWrite { .. }
                | Self::StorageDelete { .. }
                | Self::StorageKeys
        )
    }
}

/// The answer to an [`EffectRequest`].
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EffectResponse {
    pub id: u64,
    pub result: EffectResult,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EffectResult {
    Response {
        status: u16,
        headers: Vec<HttpHeader>,
        body: Bytes,
    },
    Value {
        value: Option<Bytes>,
    },
    Keys {
        keys: Vec<String>,
    },
    Rows {
        results: Vec<Rows>,
    },
    Now {
        date: Date,
        time: Time,
    },
    Message {
        /// The user pressed its button.
        pressed: bool,
    },
    Plugin {
        output: String,
    },
    Failed {
        reason: Reason,
        message: String,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Io,
    Timeout,
    Url,
    /// The data breaks a rule of a table in a database.
    Constraint,
    /// The platform can't do this at all.
    Unavailable,
    /// The user did not allow it.
    Denied,
}

/// A request with its answer, ready for the app.
pub enum Answered {
    Http(Request<HttpRequest>, HttpResult),
    Storage(Request<KeyValueOperation>, KeyValueResult),
    SecureStorage(
        Request<SecureStorageOperation>,
        Result<Option<Vec<u8>>, SecureStorageError>,
    ),
    Database(Request<DatabaseOperation>, Result<Vec<Rows>, DatabaseError>),
    Clock(Request<ClockOperation>, Now),
    Message(Request<MessageOperation>, bool),
    Plugin(Request<PluginOperation>, Result<String, PluginError>),
}

enum Waiting {
    Http(Request<HttpRequest>),
    Storage(Request<KeyValueOperation>),
    SecureStorage(Request<SecureStorageOperation>),
    Database(Request<DatabaseOperation>),
    Clock(Request<ClockOperation>),
    Message(Request<MessageOperation>),
    Plugin(Request<PluginOperation>),
}

/// The requests that the native side has not answered yet.
#[derive(Default)]
pub struct Outstanding {
    requests: HashMap<u64, Waiting>,
    last_id: u64,
}

impl Outstanding {
    /// Use ids that no earlier process of the app used. The answers to its requests can still
    /// come, and must not count for others.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn skip_used_ids(&mut self) {
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let milliseconds = time.map_or(0, |time| time.as_millis());
        self.last_id = u64::try_from(milliseconds).unwrap_or(0) * 1_000;
    }

    /// Keep the requests, and return what to send to the native side.
    pub fn register(&mut self, effects: Vec<UiEffect>) -> Vec<EffectRequest> {
        effects
            .into_iter()
            .filter_map(|effect| {
                let (effect, waiting) = match effect {
                    // The patches are in the same reply.
                    UiEffect::Render(_) => return None,
                    UiEffect::Http(request) => {
                        (http_effect(&request.operation), Waiting::Http(request))
                    }
                    UiEffect::Storage(request) => (
                        storage_effect(&request.operation),
                        Waiting::Storage(request),
                    ),
                    UiEffect::SecureStorage(request) => (
                        secure_effect(&request.operation),
                        Waiting::SecureStorage(request),
                    ),
                    UiEffect::Database(request) => (
                        database_effect(&request.operation),
                        Waiting::Database(request),
                    ),
                    UiEffect::Clock(request) => (Effect::Now, Waiting::Clock(request)),
                    UiEffect::Message(request) => {
                        let MessageOperation { text, action } = request.operation.clone();
                        (Effect::Message { text, action }, Waiting::Message(request))
                    }
                    UiEffect::Plugin(request) => {
                        (plugin_effect(&request.operation), Waiting::Plugin(request))
                    }
                };
                self.last_id += 1;
                self.requests.insert(self.last_id, waiting);
                Some(EffectRequest {
                    id: self.last_id,
                    effect,
                })
            })
            .collect()
    }

    /// Match an answer with its request. Gives `None` if no request waits for it, or if it
    /// is of the wrong kind for the clock or a message: they have no errors to tell the app.
    pub fn answer(&mut self, response: EffectResponse) -> Option<Answered> {
        Some(match self.requests.remove(&response.id)? {
            Waiting::Http(request) => Answered::Http(request, http_result(response.result)),
            Waiting::Storage(request) => {
                let result = storage_result(&request.operation, response.result);
                Answered::Storage(request, result)
            }
            Waiting::SecureStorage(request) => {
                Answered::SecureStorage(request, secure_result(response.result))
            }
            Waiting::Database(request) => {
                Answered::Database(request, database_result(response.result))
            }
            Waiting::Clock(request) => match response.result {
                EffectResult::Now { date, time } => Answered::Clock(request, Now { date, time }),
                _ => return None,
            },
            Waiting::Message(request) => match response.result {
                EffectResult::Message { pressed } => Answered::Message(request, pressed),
                _ => return None,
            },
            Waiting::Plugin(request) => Answered::Plugin(request, plugin_result(response.result)),
        })
    }
}

fn http_effect(request: &HttpRequest) -> Effect {
    Effect::Http {
        method: request.method.clone(),
        url: request.url.clone(),
        headers: request.headers.clone(),
        body: Bytes(request.body.clone()),
    }
}

fn http_result(result: EffectResult) -> HttpResult {
    match result {
        EffectResult::Response {
            status,
            headers,
            body,
        } => HttpResult::Ok(HttpResponse {
            status,
            headers,
            body: body.0,
        }),
        EffectResult::Failed { reason, message } => HttpResult::Err(match reason {
            Reason::Io | Reason::Constraint | Reason::Unavailable | Reason::Denied => {
                HttpError::Io(message)
            }
            Reason::Timeout => HttpError::Timeout,
            Reason::Url => HttpError::Url(message),
        }),
        // An error is better than a request that never ends.
        _ => HttpResult::Err(HttpError::Io(WRONG_ANSWER.into())),
    }
}

const WRONG_ANSWER: &str = "the native side gave the wrong kind of answer";

fn storage_effect(operation: &KeyValueOperation) -> Effect {
    match operation.clone() {
        KeyValueOperation::Get { key } | KeyValueOperation::Exists { key } => {
            Effect::StorageRead { key }
        }
        KeyValueOperation::Set { key, value } => Effect::StorageWrite {
            key,
            value: Bytes(value),
        },
        KeyValueOperation::Delete { key } => Effect::StorageDelete { key },
        KeyValueOperation::ListKeys { .. } => Effect::StorageKeys,
    }
}

fn storage_result(operation: &KeyValueOperation, result: EffectResult) -> KeyValueResult {
    let response = match (operation, result) {
        (_, EffectResult::Failed { reason, message }) => {
            return KeyValueResult::Err {
                error: match reason {
                    Reason::Timeout => KeyValueError::Timeout,
                    _ => KeyValueError::Io { message },
                },
            };
        }
        (KeyValueOperation::Exists { .. }, EffectResult::Value { value }) => {
            KeyValueResponse::Exists {
                is_present: value.is_some(),
            }
        }
        (operation, EffectResult::Value { value }) => {
            let value = value.map(|bytes| bytes.0).into();
            match operation {
                KeyValueOperation::Get { .. } => KeyValueResponse::Get { value },
                KeyValueOperation::Set { .. } => KeyValueResponse::Set { previous: value },
                KeyValueOperation::Delete { .. } => KeyValueResponse::Delete { previous: value },
                _ => return wrong_answer(),
            }
        }
        (KeyValueOperation::ListKeys { prefix, cursor }, EffectResult::Keys { mut keys }) => {
            // All keys fit in one answer, so no other cursor was ever given.
            if *cursor != 0 {
                return KeyValueResult::Err {
                    error: KeyValueError::CursorNotFound,
                };
            }
            keys.retain(|key| key.starts_with(prefix));
            keys.sort_unstable();
            KeyValueResponse::ListKeys {
                keys,
                next_cursor: 0,
            }
        }
        _ => return wrong_answer(),
    };
    KeyValueResult::Ok { response }
}

fn secure_effect(operation: &SecureStorageOperation) -> Effect {
    match operation.clone() {
        SecureStorageOperation::Get { key } => Effect::SecureRead { key },
        SecureStorageOperation::Set { key, value } => Effect::SecureWrite {
            key,
            value: Bytes(value),
        },
        SecureStorageOperation::Delete { key } => Effect::SecureDelete { key },
    }
}

fn secure_result(result: EffectResult) -> Result<Option<Vec<u8>>, SecureStorageError> {
    match result {
        EffectResult::Value { value } => Ok(value.map(|bytes| bytes.0)),
        EffectResult::Failed {
            reason: Reason::Unavailable,
            ..
        } => Err(SecureStorageError::Unavailable),
        EffectResult::Failed { message, .. } => Err(SecureStorageError::Failed(message)),
        _ => Err(SecureStorageError::Failed(WRONG_ANSWER.into())),
    }
}

fn database_effect(operation: &DatabaseOperation) -> Effect {
    let DatabaseOperation {
        name,
        migrations,
        statements,
    } = operation.clone();
    Effect::Database {
        name,
        migrations,
        statements,
    }
}

fn database_result(result: EffectResult) -> Result<Vec<Rows>, DatabaseError> {
    match result {
        EffectResult::Rows { results } => Ok(results),
        EffectResult::Failed { reason, message } => Err(match reason {
            Reason::Unavailable => DatabaseError::Unavailable,
            Reason::Constraint => DatabaseError::Constraint(message),
            Reason::Io | Reason::Timeout | Reason::Url | Reason::Denied => {
                DatabaseError::Failed(message)
            }
        }),
        _ => Err(DatabaseError::Failed(WRONG_ANSWER.into())),
    }
}

fn plugin_effect(operation: &PluginOperation) -> Effect {
    Effect::Plugin {
        name: operation.name.clone(),
        input: operation.input.clone(),
        #[cfg(target_arch = "wasm32")]
        run: operation.run,
    }
}

fn plugin_result(result: EffectResult) -> Result<String, PluginError> {
    match result {
        EffectResult::Plugin { output } => Ok(output),
        EffectResult::Failed {
            reason: Reason::Unavailable,
            ..
        } => Err(PluginError::Unavailable),
        EffectResult::Failed {
            reason: Reason::Denied,
            ..
        } => Err(PluginError::Denied),
        EffectResult::Failed { message, .. } => Err(PluginError::Failed(message)),
        _ => Err(PluginError::Failed(WRONG_ANSWER.into())),
    }
}

fn wrong_answer() -> KeyValueResult {
    KeyValueResult::Err {
        error: KeyValueError::Other {
            message: WRONG_ANSWER.into(),
        },
    }
}
