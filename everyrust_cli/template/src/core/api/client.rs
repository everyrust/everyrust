use everyrust_core::Command;
use everyrust_ui::{
    http::{HttpError, Response, command::RequestBuilder},
    prelude::*,
};
use serde::{Serialize, de::DeserializeOwned};

use super::ApiError;
use crate::core::env::env;

/// Sends requests to the `api_url` in `core/env`. Call it from the `data.rs` of a feature:
///
/// ```ignore
/// // TasksLoaded(Result<Vec<Task>, ApiError>)
/// ApiClient::default().get("/tasks", Event::TasksLoaded)
/// ```
///
/// Failed requests are in the log, without what was sent or received.
#[derive(Default)]
pub struct ApiClient {
    token: Option<String>,
}

impl ApiClient {
    /// Sends the token of a signed-in user with each request. To keep it after a restart,
    /// use `security` and not `storage`, which is not encrypted. It panics if a token has a line break.
    pub fn with_token(token: impl Into<String>) -> Self {
        Self {
            token: Some(token.into()),
        }
    }

    pub fn get<T, Event>(
        &self,
        path: &str,
        done: impl FnOnce(Result<T, ApiError>) -> Event + Send + 'static,
    ) -> Command<UiEffect, Event>
    where
        T: DeserializeOwned + Send + 'static,
        Event: Send + 'static,
    {
        let request = self.sign(Http::get(url(path)));
        receive(format!("GET {path}"), request, done)
    }

    /// Sends `input` as JSON.
    pub fn post<T, Event>(
        &self,
        path: &str,
        input: &impl Serialize,
        done: impl FnOnce(Result<T, ApiError>) -> Event + Send + 'static,
    ) -> Command<UiEffect, Event>
    where
        T: DeserializeOwned + Send + 'static,
        Event: Send + 'static,
    {
        let request = self.sign(Http::post(url(path)));
        send(format!("POST {path}"), request, input, done)
    }

    /// Sends `input` as JSON.
    pub fn put<T, Event>(
        &self,
        path: &str,
        input: &impl Serialize,
        done: impl FnOnce(Result<T, ApiError>) -> Event + Send + 'static,
    ) -> Command<UiEffect, Event>
    where
        T: DeserializeOwned + Send + 'static,
        Event: Send + 'static,
    {
        let request = self.sign(Http::put(url(path)));
        send(format!("PUT {path}"), request, input, done)
    }

    /// Ignores what the server says, except for an error.
    pub fn delete<Event: Send + 'static>(
        &self,
        path: &str,
        done: impl FnOnce(Result<(), ApiError>) -> Event + Send + 'static,
    ) -> Command<UiEffect, Event> {
        let name = format!("DELETE {path}");
        self.sign(Http::delete(url(path)))
            .build()
            .then_send(move |result| done(logged(&name, result).map(|_| ())))
    }

    fn sign<Event: Send + 'static>(
        &self,
        request: RequestBuilder<UiEffect, Event>,
    ) -> RequestBuilder<UiEffect, Event> {
        match &self.token {
            Some(token) => request.header("authorization", format!("Bearer {token}")),
            None => request,
        }
    }
}

fn url(path: &str) -> String {
    format!("{}/{}", env().api_url, path.trim_start_matches('/'))
}

fn send<T, Event>(
    name: String,
    request: RequestBuilder<UiEffect, Event>,
    input: &impl Serialize,
    done: impl FnOnce(Result<T, ApiError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: DeserializeOwned + Send + 'static,
    Event: Send + 'static,
{
    match request.body_json(input) {
        Ok(request) => receive(name, request, done),
        Err(error) => Command::event(done(logged(&name, Err(error)))),
    }
}

fn receive<T, Event>(
    name: String,
    request: RequestBuilder<UiEffect, Event>,
    done: impl FnOnce(Result<T, ApiError>) -> Event + Send + 'static,
) -> Command<UiEffect, Event>
where
    T: DeserializeOwned + Send + 'static,
    Event: Send + 'static,
{
    request.expect_json().build().then_send(move |result| {
        let response: Result<Response<T>, ApiError> = logged(&name, result);
        done(response.and_then(|mut response| response.take_body().ok_or(ApiError::Unexpected)))
    })
}

/// The path is in the log without its query, which can be private.
fn logged<T>(name: &str, result: Result<T, HttpError>) -> Result<T, ApiError> {
    result.map_err(|error| {
        let error = ApiError::from(error);
        let name = name.split('?').next().unwrap_or_default();
        log::warn!("{name} failed: {error:?}");
        error
    })
}
