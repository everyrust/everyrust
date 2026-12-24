//! HTTP with `fetch`, storage with IndexedDB, and the clock.

use std::cell::OnceCell;

use everyrust_http::protocol::HttpHeader;
use js_sys::{Array, Function, Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, DomException, Headers, IdbDatabase, IdbOpenDbRequest, IdbRequest, IdbTransaction,
    IdbTransactionMode, Request, RequestCache, RequestCredentials, RequestInit, Response,
};

use super::{dates, window};
use crate::effects::{Bytes, Effect, EffectResult, Reason};
use crate::plugin::PluginError;

const STORE: &str = "values";
const TIMEOUT_MS: u32 = 60_000;

pub struct Effects {
    database: String,
    opening: OnceCell<Result<Opening, JsValue>>,
    /// Set when it is open.
    open: OnceCell<IdbDatabase>,
}

struct Opening {
    request: IdbOpenDbRequest,
    done: Promise,
}

impl Effects {
    pub fn new(app: &str) -> Self {
        Self {
            database: format!("everyrust-storage/{app}"),
            opening: OnceCell::new(),
            open: OnceCell::new(),
        }
    }

    /// Start the effect. If the database is open, a write is on its way when this
    /// returns, so the user can close the page right after it.
    pub fn begin(&self, effect: Effect) -> Work {
        match self.open.get() {
            Some(database) if effect.is_storage() => Work::Stored(Stored::begin(database, &effect)),
            _ => Work::Waiting(effect),
        }
    }

    pub async fn finish(&self, work: Work) -> EffectResult {
        let result = match work {
            Work::Stored(Ok(stored)) => stored.finish().await,
            Work::Stored(Err(error)) => Err(error),
            Work::Waiting(Effect::Http {
                method,
                url,
                headers,
                body,
            }) => send(&method, &url, &headers, &body.0).await,
            Work::Waiting(Effect::Now) => {
                let (date, time) = dates::now();
                Ok(EffectResult::Now { date, time })
            }
            // A page has nowhere to keep a secret from its own scripts, and browsers have no
            // SQLite.
            Work::Waiting(
                Effect::SecureRead { .. }
                | Effect::SecureWrite { .. }
                | Effect::SecureDelete { .. }
                | Effect::Database { .. },
            ) => Ok(EffectResult::Failed {
                reason: Reason::Unavailable,
                message: String::new(),
            }),
            Work::Waiting(Effect::Plugin { input, run, .. }) => Ok(match (run.0)(input).await {
                Ok(output) => EffectResult::Plugin { output },
                Err(PluginError::Unavailable) => EffectResult::Failed {
                    reason: Reason::Unavailable,
                    message: String::new(),
                },
                Err(PluginError::Denied) => EffectResult::Failed {
                    reason: Reason::Denied,
                    message: String::new(),
                },
                Err(PluginError::Failed(message)) => EffectResult::Failed {
                    reason: Reason::Io,
                    message,
                },
            }),
            // These continue in the order in which they came, and before any later one,
            // because all of them wait for the same promise.
            Work::Waiting(effect) => match self.database().await {
                Ok(database) => match Stored::begin(database, &effect) {
                    Ok(stored) => stored.finish().await,
                    Err(error) => Err(error),
                },
                Err(error) => Err(error),
            },
        };
        result.unwrap_or_else(|error| failed(&error))
    }

    async fn database(&self) -> Result<&IdbDatabase, JsValue> {
        let opening = self.opening.get_or_init(|| open(&self.database)).as_ref();
        let opening = opening.map_err(Clone::clone)?;
        if JsFuture::from(opening.done.clone()).await.is_err() {
            return Err(error_of(opening.request.error()));
        }
        let database = opening.request.result()?.dyn_into()?;
        Ok(self.open.get_or_init(|| database))
    }
}

/// An effect that was started.
pub enum Work {
    Stored(Result<Stored, JsValue>),
    Waiting(Effect),
}

/// A storage effect in progress. The database runs them in the order in which they
/// were started.
pub struct Stored {
    transaction: IdbTransaction,
    complete: Promise,
    request: IdbRequest,
    is_keys: bool,
}

impl Stored {
    fn begin(database: &IdbDatabase, effect: &Effect) -> Result<Self, JsValue> {
        let mode = match effect {
            Effect::StorageWrite { .. } | Effect::StorageDelete { .. } => {
                IdbTransactionMode::Readwrite
            }
            _ => IdbTransactionMode::Readonly,
        };
        let transaction = database.transaction_with_str_and_mode(STORE, mode)?;
        let complete = promise(|resolve, reject| {
            transaction.set_oncomplete(Some(resolve));
            transaction.set_onabort(Some(reject));
        });
        let store = transaction.object_store(STORE)?;
        // This request sees the value from before the change.
        let request = match effect {
            Effect::StorageKeys => store.get_all_keys()?,
            Effect::StorageRead { key }
            | Effect::StorageWrite { key, .. }
            | Effect::StorageDelete { key } => store.get(&key.into())?,
            Effect::Http { .. }
            | Effect::SecureRead { .. }
            | Effect::SecureWrite { .. }
            | Effect::SecureDelete { .. }
            | Effect::Database { .. }
            | Effect::Now
            | Effect::Message { .. }
            | Effect::Plugin { .. } => {
                unreachable!("not a storage effect")
            }
        };
        match effect {
            Effect::StorageWrite { key, value } => {
                store.put_with_key(&Uint8Array::from(&value.0[..]), &key.into())?;
            }
            Effect::StorageDelete { key } => {
                store.delete(&key.into())?;
            }
            _ => {}
        }
        // Don't wait for the page to say that there is nothing more to come.
        // `web-sys` marks it as deprecated without a reason. The standard doesn't.
        #[allow(deprecated)]
        transaction.commit()?;
        Ok(Self {
            transaction,
            complete,
            request,
            is_keys: matches!(effect, Effect::StorageKeys),
        })
    }

    async fn finish(self) -> Result<EffectResult, JsValue> {
        if JsFuture::from(self.complete).await.is_err() {
            return Err(error_of(Ok(self.transaction.error())));
        }
        let result = self.request.result()?;
        Ok(if self.is_keys {
            EffectResult::Keys {
                keys: Array::from(&result)
                    .iter()
                    .filter_map(|key| key.as_string())
                    .collect(),
            }
        } else {
            EffectResult::Value {
                value: (!result.is_undefined()).then(|| Bytes(Uint8Array::new(&result).to_vec())),
            }
        })
    }
}

pub fn promise(setup: impl Fn(&Function, &Function)) -> Promise {
    Promise::new(&mut |resolve, reject| setup(&resolve, &reject))
}

fn open(name: &str) -> Result<Opening, JsValue> {
    let factory = window()
        .indexed_db()?
        .ok_or_else(|| JsValue::from_str("this browser has no storage"))?;
    let request = factory.open_with_u32(name, 1)?;
    let upgraded = request.clone();
    let create_store = Closure::once_into_js(move || {
        let database: IdbDatabase = upgraded
            .result()
            .expect("the database is open during an upgrade")
            .unchecked_into();
        database
            .create_object_store(STORE)
            .expect("a new database is empty");
    });
    request.set_onupgradeneeded(Some(create_store.unchecked_ref()));
    let done = promise(|resolve, reject| {
        request.set_onsuccess(Some(resolve));
        request.set_onerror(Some(reject));
    });
    Ok(Opening { request, done })
}

async fn send(
    method: &str,
    url: &str,
    headers: &[HttpHeader],
    body: &[u8],
) -> Result<EffectResult, JsValue> {
    let options = RequestInit::new();
    options.set_method(method);
    // No cookies or cache, as on the other platforms.
    options.set_credentials(RequestCredentials::Omit);
    options.set_cache(RequestCache::NoStore);
    options.set_signal(Some(&AbortSignal::timeout_with_u32(TIMEOUT_MS)));
    if !body.is_empty() {
        options.set_body(&Uint8Array::from(body));
    }
    let sent = Headers::new()?;
    for header in headers {
        sent.append(&header.name, &header.value)?;
    }
    options.set_headers(&sent);

    let request = Request::new_with_str_and_init(url, &options)?;
    let response: Response = JsFuture::from(window().fetch_with_request(&request))
        .await?
        .dyn_into()?;
    let body = JsFuture::from(response.array_buffer()?).await?;
    let headers = Array::from(&response.headers())
        .iter()
        .filter_map(|pair| {
            let pair: Array = pair.dyn_into().ok()?;
            Some(HttpHeader {
                name: pair.get(0).as_string()?,
                value: pair.get(1).as_string()?,
            })
        })
        .collect();
    Ok(EffectResult::Response {
        status: response.status(),
        headers,
        body: Bytes(Uint8Array::new(&body).to_vec()),
    })
}

fn error_of(error: Result<Option<DomException>, JsValue>) -> JsValue {
    match error {
        Ok(Some(error)) => error.into(),
        Ok(None) => JsValue::from_str("the storage gave no reason"),
        Err(error) => error,
    }
}

/// The name of the error, and what it says.
pub fn text_of(error: &JsValue) -> (String, String) {
    if let Some(error) = error.dyn_ref::<DomException>() {
        (error.name(), error.message())
    } else if let Some(error) = error.dyn_ref::<js_sys::Error>() {
        (error.name().into(), error.message().into())
    } else {
        let message = error.as_string().unwrap_or_else(|| format!("{error:?}"));
        (String::new(), message)
    }
}

fn failed(error: &JsValue) -> EffectResult {
    let (name, message) = text_of(error);
    EffectResult::Failed {
        reason: if name == "TimeoutError" {
            Reason::Timeout
        } else {
            Reason::Io
        },
        message,
    }
}
