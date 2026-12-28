use std::fmt;

use everyrust_http::protocol::{HttpHeader, HttpRequest};

use crate::{Next, receive, table::PATH};

/// Where the jobs go, and as whom:
/// `Server::new("https://api.example.com").bearer(token).account(user_id)`.
#[derive(Clone, PartialEq, Eq)]
pub struct Server {
    address: String,
    headers: Vec<HttpHeader>,
    pub(crate) account: Option<String>,
}

impl Server {
    /// The part of the URL before the path of each job.
    ///
    /// Use `https`. Otherwise others in the same network can read everything, and the sign-in
    /// page of a Wi-Fi can answer as if it were your server.
    #[must_use]
    pub fn new(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            headers: Vec::new(),
            account: None,
        }
    }

    /// Sends the token of the user with each job.
    #[must_use]
    pub fn bearer(self, token: impl fmt::Display) -> Self {
        self.header("Authorization", format!("Bearer {token}"))
    }

    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(HttpHeader {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    /// Sends only the jobs of this [`Job::account`](crate::Job::account). Without it, only those
    /// that have none.
    #[must_use]
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    pub(crate) fn request(&self, job: &Next) -> HttpRequest {
        let body = job.body.as_deref().map(str::as_bytes);
        self.http(&job.method, &job.path, Some(&job.key), body)
    }

    /// Asks for what changed since the `cursor`.
    pub(crate) fn changes(&self, cursor: Option<&str>) -> HttpRequest {
        let path = cursor.map_or_else(
            || PATH.to_owned(),
            |cursor| format!("{PATH}?since={}", receive::encode(cursor)),
        );
        self.http("GET", &path, None, None)
    }

    fn http(
        &self,
        method: &str,
        path: &str,
        key: Option<&str>,
        body: Option<&[u8]>,
    ) -> HttpRequest {
        let mut headers = self.headers.clone();
        let mut add = |name: &str, value: &str| {
            headers.push(HttpHeader {
                name: name.into(),
                value: value.into(),
            });
        };
        add("Accept", "application/json");
        if let Some(key) = key {
            add("Idempotency-Key", key);
        }
        if body.is_some() {
            add("Content-Type", "application/json");
        }
        HttpRequest {
            method: method.into(),
            // There is always one `/` in between. Otherwise a path such as `@example.org` would
            // make another server of it, which would then get the token.
            url: format!(
                "{}/{}",
                self.address.trim_end_matches('/'),
                path.trim_start_matches('/')
            ),
            headers,
            body: body.unwrap_or_default().to_vec(),
        }
    }
}

/// Without the values of the headers, because one can be a token.
impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}
