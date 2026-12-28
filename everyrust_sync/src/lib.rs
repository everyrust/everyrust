#![doc = include_str!("../README.md")]

mod job;
mod receive;
mod server;
mod table;
#[cfg(feature = "testing")]
pub mod testing;

use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use everyrust_core::{Command, Request, command::CommandContext};
use everyrust_db::{Database, DatabaseError, DatabaseOperation, Statement, params};
use everyrust_http::{
    HttpError,
    protocol::{HttpRequest, HttpResponse, HttpResult},
};
use serde::{Deserialize, de::DeserializeOwned};

pub use job::{Job, Waiting};
pub use server::Server;
pub use table::{Change, Synced};

/// The migration that makes the table of the outbox. Add it to those of your [`Database`].
///
/// Your SQL can read the table, for example to show which bills still wait. A job is gone from it
/// when the server has it. These columns stay as they are:
///
/// - `key`: a random text, which is also the `Idempotency-Key` that the server gets
/// - `about` and `account`: what the app gave to the [`Job`]
/// - `created_at`: in seconds since 1970
/// - `status` and `error`: what the server said when it refused the job, or `NULL` if it waits
pub const TABLE: &str = "CREATE TABLE everyrust_outbox (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    account TEXT,
    about TEXT,
    body TEXT,
    created_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s', 'now') AS INTEGER)),
    status INTEGER,
    error TEXT
)";

/// The migration that makes the table of what the device knows about the changes of the others.
///
/// Add it to those of your [`Database`] if it has a [`Synced`] table. It keeps how far the device
/// got with the changes, and the time of its newest change.
pub const REPLICA: &str = "CREATE TABLE everyrust_replica (
    account TEXT PRIMARY KEY,
    cursor TEXT,
    clock INTEGER NOT NULL DEFAULT 0
)";

/// Most of what a server says about a mistake is short. A page in HTML is not.
const LONGEST_ERROR: usize = 2000;

/// The [`Job`]s in a [`Database`] that the server doesn't have yet.
#[derive(Debug, Clone, Copy)]
pub struct Outbox {
    database: Database,
    on_sent: fn(&Sent) -> Vec<Statement>,
    receive: &'static [Synced],
}

impl Outbox {
    /// `database` has [`TABLE`] in its migrations.
    #[must_use]
    pub const fn new(database: Database) -> Self {
        Self {
            database,
            on_sent: |_| Vec::new(),
            receive: &[],
        }
    }

    /// Also brings what the others changed in these tables, after the jobs reached the server.
    /// `database` has [`REPLICA`] in its migrations then.
    #[must_use]
    pub const fn receive(mut self, tables: &'static [Synced]) -> Self {
        self.receive = tables;
        self
    }

    /// Changes the database when the server has a job, for example to keep the number that the
    /// server gave to a bill. It is done together with removing the job, both or none.
    ///
    /// If one of the statements fails, the job stays, and the next time the server gets it again.
    #[must_use]
    pub const fn on_sent(mut self, statements: fn(&Sent) -> Vec<Statement>) -> Self {
        self.on_sent = statements;
        self
    }

    /// Everything in the outbox, in the order in which it is sent. Those that the server refused
    /// have a [`status`](Waiting::status).
    pub fn jobs<Effect, Event>(
        self,
        done: impl FnOnce(Result<Vec<Waiting>, DatabaseError>) -> Event + Send + 'static,
    ) -> Command<Effect, Event>
    where
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        self.database
            .query(
                "SELECT key, method, path, account, about, created_at, status, error
                FROM everyrust_outbox ORDER BY position",
                params![],
            )
            .then_send(done)
    }
}

/// The statement that sends a refused job again with the next [`Sender::send`].
#[must_use]
pub fn retry(key: &str) -> Statement {
    Statement::new(
        "UPDATE everyrust_outbox SET status = NULL, error = NULL WHERE key = ?",
        params![key],
    )
}

/// The statement that takes a job out of the outbox. Put it into the same transaction as the
/// statements that undo what the user did.
///
/// Do it only with a job that was refused. The server can have one that waits already, if its
/// answer got lost.
#[must_use]
pub fn discard(key: &str) -> Statement {
    Statement::new("DELETE FROM everyrust_outbox WHERE key = ?", params![key])
}

/// A job that the server has now, for [`Outbox::on_sent`].
#[derive(Clone, PartialEq, Eq)]
pub struct Sent {
    /// What the app gave to [`Job::about`].
    pub about: Option<String>,
    pub path: String,
    /// What the server answered.
    pub body: Vec<u8>,
}

impl Sent {
    /// What the server answered, if it is JSON for a `T`.
    #[must_use]
    pub fn json<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// Without the data, so that it never gets into a log.
impl fmt::Debug for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sent")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// What a [`Sender`] did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// So many jobs reached the server.
    pub sent: u32,
    /// So many were refused. They stay in the outbox until you [`retry`] or [`discard`] them.
    pub refused: u32,
    /// So many rows came from the server, new, changed or removed.
    pub received: u32,
    /// Why the rest still waits, or `None` if there is no rest.
    pub stopped: Option<Stopped>,
}

/// Why a [`Sender`] did not go on. No job is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stopped {
    /// There is no connection, or the server can't be reached.
    Offline,
    /// The server wants the user to sign in again (401).
    SignedOut,
    /// The server has a problem of its own, or too much to do. This is its status. A server
    /// that answers with something that is not a list of changes has status 200 here.
    ServerProblem(u16),
    /// The address of the [`Server`] and the path of the job are not a URL together. Encode text
    /// that you put into a path.
    Address(String),
    /// The database of the app gave an error.
    Database(DatabaseError),
}

/// Sends the jobs of an [`Outbox`]. Keep one in your model.
///
/// A second [`send`](Self::send) doesn't run next to the first one, so a job is not sent twice at
/// the same time.
#[derive(Debug, Default)]
pub struct Sender(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    is_running: bool,
    /// Asked for in the meantime.
    next: Option<(Outbox, Server)>,
}

impl Sender {
    /// Sends all jobs one after the other, in the order in which the user did them, and then
    /// gives the app one event.
    ///
    /// Call it whenever a job could get through: when the app starts and comes back, when there
    /// is a network again, and after each new job. If it is still busy, it looks again when it
    /// is done, with the new `server`, and only the first call gets an event.
    pub fn send<Effect, Event>(
        &self,
        outbox: Outbox,
        server: Server,
        done: impl FnOnce(Report) -> Event + Send + 'static,
    ) -> Command<Effect, Event>
    where
        Effect: Send + From<Request<DatabaseOperation>> + From<Request<HttpRequest>> + 'static,
        Event: Send + 'static,
    {
        let mut state = lock(&self.0);
        if state.is_running {
            state.next = Some((outbox, server));
            return Command::done();
        }
        state.is_running = true;
        drop(state);
        let run = Run(Arc::clone(&self.0));
        Command::new(|ctx| async move {
            let mut report = Report::default();
            let mut next = Some((outbox, server));
            while let Some((outbox, server)) = next {
                report.stopped = outbox.sync(&server, &mut report, &ctx).await.err();
                next = lock(&run.0).next.take();
            }
            drop(run);
            ctx.send_event(done(report));
        })
    }
}

/// Also ends if the command is dropped before it is done.
struct Run(Arc<Mutex<State>>);

impl Drop for Run {
    fn drop(&mut self) {
        *lock(&self.0) = State::default();
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The next job to send.
#[derive(Deserialize)]
pub(crate) struct Next {
    pub key: String,
    pub method: String,
    pub path: String,
    pub about: Option<String>,
    pub body: Option<String>,
}

impl Outbox {
    /// Sends the jobs, and then brings the changes of the others until there are no more.
    async fn sync<Effect, Event>(
        self,
        server: &Server,
        report: &mut Report,
        ctx: &CommandContext<Effect, Event>,
    ) -> Result<(), Stopped>
    where
        Effect: Send + From<Request<DatabaseOperation>> + From<Request<HttpRequest>> + 'static,
        Event: Send + 'static,
    {
        loop {
            self.send_all(server, report, ctx).await?;
            if self.receive.is_empty() || self.receive_all(server, report, ctx).await? {
                return Ok(());
            }
        }
    }

    /// Gives `false` if the user changed something in the meantime, which the server has to get
    /// first.
    async fn receive_all<Effect, Event>(
        self,
        server: &Server,
        report: &mut Report,
        ctx: &CommandContext<Effect, Event>,
    ) -> Result<bool, Stopped>
    where
        Effect: Send + From<Request<DatabaseOperation>> + From<Request<HttpRequest>> + 'static,
        Event: Send + 'static,
    {
        let account = server.account.clone();
        loop {
            let known = self
                .database
                .first::<receive::Known, _, _>(receive::KNOWN, params![account.clone()]);
            let known = known.into_future(ctx.clone()).await;
            let known = known.map_err(Stopped::Database)?;
            let Some(known) = known.filter(|known| known.waiting == 0) else {
                return Ok(false);
            };
            let result = Command::request_from_shell(server.changes(known.cursor.as_deref()))
                .into_future(ctx.clone())
                .await;
            let feed = match Verdict::of(result)? {
                Verdict::Sent(body) => serde_json::from_slice::<receive::Feed>(&body)
                    .map_err(|_| Stopped::ServerProblem(200))?,
                Verdict::Refused { status, .. } => return Err(Stopped::ServerProblem(status)),
            };
            let (statements, count) =
                receive::statements(&feed, self.receive, account.as_deref(), &known);
            let done = self.database.transaction(statements);
            let done = done.into_future(ctx.clone()).await;
            let changed = done.map_err(Stopped::Database)?;
            if changed.last() == Some(&0) {
                return Ok(false);
            }
            report.received += count;
            if !feed.more {
                return Ok(true);
            }
        }
    }

    async fn send_all<Effect, Event>(
        self,
        server: &Server,
        report: &mut Report,
        ctx: &CommandContext<Effect, Event>,
    ) -> Result<(), Stopped>
    where
        Effect: Send + From<Request<DatabaseOperation>> + From<Request<HttpRequest>> + 'static,
        Event: Send + 'static,
    {
        loop {
            // The user can add jobs in the meantime, so ask for one at a time.
            let next = self.database.first::<Next, _, _>(
                "SELECT key, method, path, about, body FROM everyrust_outbox
                WHERE status IS NULL AND account IS ? ORDER BY position LIMIT 1",
                params![server.account.clone()],
            );
            let next = next.into_future(ctx.clone()).await;
            let Some(job) = next.map_err(Stopped::Database)? else {
                return Ok(());
            };
            let result = Command::request_from_shell(server.request(&job))
                .into_future(ctx.clone())
                .await;
            let verdict = Verdict::of(result)?;
            let is_sent = matches!(verdict, Verdict::Sent(_));
            let statements = match verdict {
                Verdict::Sent(body) => {
                    let mut statements = vec![discard(&job.key)];
                    statements.extend((self.on_sent)(&Sent {
                        about: job.about,
                        path: job.path,
                        body,
                    }));
                    statements
                }
                Verdict::Refused { status, error } => vec![Statement::new(
                    "UPDATE everyrust_outbox SET status = ?, error = ? WHERE key = ?",
                    params![status, error, job.key],
                )],
            };
            let done = self.database.transaction(statements);
            let done = done.into_future(ctx.clone()).await;
            done.map_err(Stopped::Database)?;
            if is_sent {
                report.sent += 1;
            } else {
                report.refused += 1;
            }
        }
    }
}

enum Verdict {
    Sent(Vec<u8>),
    /// The same job would be refused again.
    Refused {
        status: u16,
        error: String,
    },
}

impl Verdict {
    /// An error if the job itself can still be fine.
    fn of(result: HttpResult) -> Result<Self, Stopped> {
        let HttpResponse { status, body, .. } = match result {
            HttpResult::Ok(response) => response,
            HttpResult::Err(HttpError::Url(error)) => return Err(Stopped::Address(error)),
            HttpResult::Err(_) => return Err(Stopped::Offline),
        };
        match status {
            200..=299 => Ok(Self::Sent(body)),
            401 => Err(Stopped::SignedOut),
            // "Request Timeout", "Too Early" and "Too Many Requests".
            408 | 425 | 429 => Err(Stopped::ServerProblem(status)),
            400..=499 => Ok(Self::Refused {
                status,
                error: String::from_utf8_lossy(&body)
                    .chars()
                    .take(LONGEST_ERROR)
                    .collect(),
            }),
            _ => Err(Stopped::ServerProblem(status)),
        }
    }
}
