use std::fmt;

use everyrust_db::{Statement, Value, params};
use serde::Deserialize;

/// A request that has to reach the server: `Job::post("/bills").json(json!({ "cents": 500 }))`.
///
/// It is a [`Statement`] in the end, with [`save`](Self::save) or [`save_rows`](Self::save_rows).
/// Put it into the same transaction as the change itself. Then the device has both or none.
#[derive(Clone, PartialEq, Eq)]
#[must_use = "a job is only there after its statement is done"]
pub struct Job {
    method: &'static str,
    path: String,
    about: Option<String>,
    account: Option<String>,
    body: Option<String>,
}

impl Job {
    /// `path` is the part after the address of the [`Server`](crate::Server), such as `/bills`.
    pub fn post(path: impl Into<String>) -> Self {
        Self::new("POST", path)
    }

    pub fn put(path: impl Into<String>) -> Self {
        Self::new("PUT", path)
    }

    pub fn patch(path: impl Into<String>) -> Self {
        Self::new("PATCH", path)
    }

    pub fn delete(path: impl Into<String>) -> Self {
        Self::new("DELETE", path)
    }

    fn new(method: &'static str, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            about: None,
            account: None,
            body: None,
        }
    }

    /// What the server gets.
    #[allow(clippy::needless_pass_by_value)] // It reads better without a `&`.
    pub fn json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body.to_string());
        self
    }

    /// What the job is about, such as the id of a bill. With it, the app finds the job of a row
    /// again, and the row of a [`Sent`](crate::Sent). Several jobs can be about the same thing.
    pub fn about(mut self, id: impl Into<String>) -> Self {
        self.about = Some(id.into());
        self
    }

    /// Whose job it is. Only a [`Server::account`](crate::Server::account) with the same value
    /// sends it. Use it if another user can sign in on the same device.
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// The statement that puts the job at the end of the outbox.
    #[must_use]
    pub fn save(self) -> Statement {
        Statement::new(
            "INSERT INTO everyrust_outbox (method, path, account, about, body)
            VALUES (?, ?, ?, ?, ?)",
            params![self.method, self.path, self.account, self.about, self.body],
        )
    }

    /// The statement that makes one job for each row that `sql` gives. A row has two columns:
    /// what the job is [`about`](Self::about), and its JSON.
    ///
    /// Use it for values that are only in the database, such as an id that SQL made:
    ///
    /// ```
    /// # use everyrust_db::params;
    /// # use everyrust_sync::Job;
    /// # let product = 1;
    /// Job::post("/bills").save_rows(
    ///     "SELECT id, json_object('id', id, 'cents', cents) FROM bill WHERE product = ?",
    ///     params![product],
    /// )
    /// # ;
    /// ```
    ///
    /// The values of [`about`](Self::about) and [`json`](Self::json) are not used then.
    #[must_use]
    pub fn save_rows(self, sql: &str, params: Vec<Value>) -> Statement {
        let mut all = params![self.method, self.path, self.account];
        all.extend(params);
        Statement::new(
            format!(
                "INSERT INTO everyrust_outbox (method, path, account, about, body)
                SELECT ?, ?, ?, * FROM ({sql}\n)"
            ),
            all,
        )
    }
}

/// Without the data of the user, so that it never gets into a log.
impl fmt::Debug for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("method", &self.method)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// A job that is in the outbox, from [`Outbox::jobs`](crate::Outbox::jobs).
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// For [`retry`](crate::retry) and [`discard`](crate::discard).
    pub key: String,
    pub method: String,
    pub path: String,
    pub account: Option<String>,
    pub about: Option<String>,
    /// When the user did it, in seconds since 1970.
    pub created_at: i64,
    /// The status with which the server refused it, such as 422. `None` if it still waits.
    pub status: Option<u16>,
    /// What the server said when it refused it.
    pub error: Option<String>,
}
