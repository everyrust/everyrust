#![doc = include_str!("../README.md")]

mod row;
mod sql;
#[cfg(feature = "testing")]
pub mod testing;
mod value;

use std::{fmt, future::Future};

use everyrust_core::{Command, Request, capability::Operation, command::RequestBuilder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

pub use value::Value;

/// A `SQLite` database on the device.
///
/// It is there as soon as it is used: the platform makes the file and brings the tables up to
/// date before the first statement.
#[derive(Debug, Clone, Copy)]
pub struct Database {
    name: &'static str,
    migrations: &'static [&'static str],
}

impl Database {
    /// The database with this name, which is also the name of its file. An app can have several.
    ///
    /// `migrations` make the tables, with one SQL statement each. The device remembers how many
    /// of them it has done, and does only the new ones. So **add new ones at the end, and never
    /// change or remove one** that a user has.
    ///
    /// They are done all or not at all. Foreign keys are off in the meantime and checked at the
    /// end, so that a migration can replace a table.
    ///
    /// # Panics
    ///
    /// If the name has other characters than `a` to `z`, `0` to `9`, `-` and `_`. In a `const`,
    /// this is an error of the compiler.
    #[must_use]
    pub const fn new(name: &'static str, migrations: &'static [&'static str]) -> Self {
        let bytes = name.as_bytes();
        assert!(!bytes.is_empty(), "a database needs a name");
        let mut i = 0;
        while i < bytes.len() {
            assert!(
                matches!(bytes[i], b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'),
                "the name of a database can only have a-z, 0-9, - and _"
            );
            i += 1;
        }
        Self { name, migrations }
    }

    /// All rows, each as a `T`: a struct with a field for each column, a tuple, or the value
    /// itself if there is one column.
    ///
    /// Every row is in memory and crosses to Rust, so use `LIMIT` for a long table.
    #[must_use]
    pub fn query<T, Effect, Event>(
        self,
        sql: &str,
        params: Vec<Value>,
    ) -> RequestBuilder<
        Effect,
        Event,
        impl Future<Output = Result<Vec<T>, DatabaseError>> + use<T, Effect, Event>,
    >
    where
        T: DeserializeOwned + 'static,
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        self.request(vec![Statement::new(sql, params)])
            .map(|result| row::read(one(result?)?).map_err(|e| DatabaseError::Row(e.to_string())))
    }

    /// The first row, or `None` if there is none.
    #[must_use]
    pub fn first<T, Effect, Event>(
        self,
        sql: &str,
        params: Vec<Value>,
    ) -> RequestBuilder<
        Effect,
        Event,
        impl Future<Output = Result<Option<T>, DatabaseError>> + use<T, Effect, Event>,
    >
    where
        T: DeserializeOwned + 'static,
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        self.query(sql, params)
            .map(|rows| rows.map(|rows: Vec<T>| rows.into_iter().next()))
    }

    /// Changes data, and gives the number of rows that it inserted, updated or deleted.
    #[must_use]
    pub fn execute<Effect, Event>(
        self,
        sql: &str,
        params: Vec<Value>,
    ) -> RequestBuilder<
        Effect,
        Event,
        impl Future<Output = Result<u64, DatabaseError>> + use<Effect, Event>,
    >
    where
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        self.request(vec![Statement::new(sql, params)])
            .map(|result| Ok(one(result?)?.changed))
    }

    /// Does all statements or, if one fails or the app is closed, none of them. Gives the number
    /// of rows that each one changed.
    #[must_use]
    pub fn transaction<Effect, Event>(
        self,
        statements: impl IntoIterator<Item = Statement>,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<u64>, DatabaseError>>>
    where
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        self.request(statements.into_iter().collect())
            .map(|result| Ok(result?.iter().map(|rows| rows.changed).collect()))
    }

    fn request<Effect, Event>(
        self,
        mut statements: Vec<Statement>,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Rows>, DatabaseError>>>
    where
        Effect: Send + From<Request<DatabaseOperation>> + 'static,
        Event: Send + 'static,
    {
        let mut migrations = self.migrations;
        let texts = statements.iter().map(|statement| statement.sql.as_str());
        let mistake = migrations
            .iter()
            .copied()
            .chain(texts)
            .find_map(|sql| sql::mistake(sql).map(|mistake| format!("{mistake}: {sql}")));
        if mistake.is_some() {
            // The app still gets an answer, but nothing happens.
            statements.clear();
            migrations = &[];
        }
        let expected = statements.len();
        Command::request_from_shell(DatabaseOperation {
            name: self.name,
            migrations,
            statements,
        })
        .map(move |result| {
            if let Some(mistake) = mistake {
                return Err(DatabaseError::Failed(mistake));
            }
            let results = result?;
            if results.len() == expected {
                Ok(results)
            } else {
                Err(DatabaseError::Failed(
                    "the native side gave another number of results".into(),
                ))
            }
        })
    }
}

fn one(results: Vec<Rows>) -> Result<Rows, DatabaseError> {
    let only = results.into_iter().next();
    only.ok_or_else(|| DatabaseError::Failed("the native side gave no result".into()))
}

/// The values for the `?` in SQL, in their order: `params![name, 12.5, None::<i64>]`.
///
/// Always give values like this. Text that you put into the SQL yourself can change what it does.
#[macro_export]
macro_rules! params {
    ($($value:expr),* $(,)?) => {
        ::std::vec::Vec::<$crate::Value>::from([$($crate::Value::from($value)),*])
    };
}

/// One SQL statement with its values, for [`Database::transaction`].
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Statement {
    pub sql: String,
    pub params: Vec<Value>,
}

impl Statement {
    #[must_use]
    pub fn new(sql: impl Into<String>, params: Vec<Value>) -> Self {
        Self {
            sql: sql.into(),
            params,
        }
    }
}

/// Without the values, so that the data of a user never gets into a log.
impl fmt::Debug for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Statement")
            .field("sql", &self.sql)
            .finish_non_exhaustive()
    }
}

/// The request that [`Database`] makes: do the new migrations, and then all statements or none.
/// The answer has one [`Rows`] for each statement.
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseOperation {
    pub name: &'static str,
    pub migrations: &'static [&'static str],
    pub statements: Vec<Statement>,
}

impl Operation for DatabaseOperation {
    type Output = Result<Vec<Rows>, DatabaseError>;
}

/// What a statement gave.
#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct Rows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// The number of rows that the statement inserted, updated or deleted.
    pub changed: u64,
}

/// Without the values, so that the data of a user never gets into a log.
impl fmt::Debug for Rows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rows")
            .field("columns", &self.columns)
            .field("rows", &self.rows.len())
            .field("changed", &self.changed)
            .finish()
    }
}

/// The texts are for developers.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum DatabaseError {
    /// This platform has no database, such as a browser.
    #[error("this platform has no database")]
    Unavailable,
    /// The data breaks a rule of a table, such as `UNIQUE`, `NOT NULL` or `CHECK`.
    #[error("the data breaks a rule of the table: {0}")]
    Constraint(String),
    /// The statements were done, but a row is not what the app expects.
    #[error("a row is not what the app expects: {0}")]
    Row(String),
    /// Anything else, such as a mistake in the SQL or a full disk. Nothing was changed.
    #[error("the database failed: {0}")]
    Failed(String),
}
