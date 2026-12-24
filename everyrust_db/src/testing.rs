//! A real database in memory, for the tests of an app.

use rusqlite::{
    Connection, ErrorCode, params_from_iter,
    types::{ToSqlOutput, ValueRef},
};

use crate::{DatabaseError, DatabaseOperation, Rows, Statement, Value};

/// Does what the platforms do, so that a test runs the SQL of the app:
///
/// ```ignore
/// let database = TestDatabase::default();
/// let mut request = command.effects().find_map(UiEffect::into_database).unwrap();
/// let result = database.run(&request.operation);
/// request.resolve(result).unwrap();
/// ```
///
/// Use one for each [`Database`](crate::Database). A phone can have an older `SQLite`, so new
/// SQL has to be tried there too.
#[derive(Debug)]
pub struct TestDatabase(Connection);

impl Default for TestDatabase {
    fn default() -> Self {
        let connection = Connection::open_in_memory().expect("there is memory for a database");
        connection
            .pragma_update(None, "foreign_keys", true)
            .expect("the setting exists");
        Self(connection)
    }
}

impl TestDatabase {
    /// The answer to the operation.
    ///
    /// # Errors
    ///
    /// The same as on a device.
    pub fn run(&self, operation: &DatabaseOperation) -> Result<Vec<Rows>, DatabaseError> {
        self.migrate(operation.migrations)?;
        self.all_or_nothing(|| operation.statements.iter().map(|s| self.one(s)).collect())
    }

    fn migrate(&self, migrations: &[&str]) -> Result<(), DatabaseError> {
        let done: usize = self
            .0
            .pragma_query_value(None, "user_version", |row| row.get(0))?;
        if done == migrations.len() {
            return Ok(());
        }
        let Some(new) = migrations.get(done..) else {
            return Err(DatabaseError::Failed(
                "a newer version of the app made the database".into(),
            ));
        };
        self.0.pragma_update(None, "foreign_keys", false)?;
        let result = self.all_or_nothing(|| {
            for sql in new {
                self.one(&Statement::new(*sql, Vec::new()))?;
            }
            let check = Statement::new("PRAGMA foreign_key_check", Vec::new());
            if !self.one(&check)?.rows.is_empty() {
                return Err(DatabaseError::Constraint(
                    "FOREIGN KEY constraint failed after the migrations".into(),
                ));
            }
            Ok(self
                .0
                .pragma_update(None, "user_version", migrations.len())?)
        });
        self.0.pragma_update(None, "foreign_keys", true)?;
        result
    }

    fn all_or_nothing<T>(
        &self,
        work: impl FnOnce() -> Result<T, DatabaseError>,
    ) -> Result<T, DatabaseError> {
        self.0.execute_batch("BEGIN IMMEDIATE")?;
        let result = work().and_then(|value| {
            self.0.execute_batch("COMMIT")?;
            Ok(value)
        });
        if result.is_err() && !self.0.is_autocommit() {
            self.0.execute_batch("ROLLBACK")?;
        }
        result
    }

    fn one(&self, statement: &Statement) -> Result<Rows, DatabaseError> {
        let before = self.0.total_changes();
        let mut prepared = self.0.prepare(&statement.sql)?;
        let columns: Vec<String> = prepared
            .column_names()
            .into_iter()
            .map(Into::into)
            .collect();
        let mut rows = Vec::new();
        let mut found = prepared.query(params_from_iter(&statement.params))?;
        while let Some(row) = found.next()? {
            let values = (0..columns.len()).map(|i| Ok(row.get_ref(i)?.into()));
            rows.push(values.collect::<Result<_, rusqlite::Error>>()?);
        }
        let is_change = self.0.total_changes() > before;
        Ok(Rows {
            columns,
            rows,
            changed: if is_change { self.0.changes() } else { 0 },
        })
    }
}

impl rusqlite::ToSql for Value {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(match self {
            Self::Null => ValueRef::Null,
            Self::Integer(value) => ValueRef::Integer(*value),
            Self::Real(value) => ValueRef::Real(*value),
            Self::Text(value) => ValueRef::Text(value.as_bytes()),
            Self::Blob(value) => ValueRef::Blob(value),
        }))
    }
}

impl From<ValueRef<'_>> for Value {
    fn from(value: ValueRef<'_>) -> Self {
        match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(value) => Self::Integer(value),
            ValueRef::Real(value) => Self::Real(value),
            ValueRef::Text(value) => Self::Text(String::from_utf8_lossy(value).into_owned()),
            ValueRef::Blob(value) => Self::Blob(value.to_vec()),
        }
    }
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        let message = error.to_string();
        match error.sqlite_error_code() {
            Some(ErrorCode::ConstraintViolation) => Self::Constraint(message),
            _ => Self::Failed(message),
        }
    }
}
