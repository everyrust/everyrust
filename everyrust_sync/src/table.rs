use std::fmt;

use everyrust_db::{Statement, Value, params};

/// A table that is also on the server, and on the other devices of the user:
/// `Synced::new("product", &["name", "stock"])`.
///
/// Its key is the column `id`, and `columns` are the others that the server gets. Change its rows
/// with [`insert`](Self::insert), [`update`](Self::update) and [`delete`](Self::delete), which
/// also put the change into the outbox. [`Outbox::receive`](crate::Outbox::receive) brings what
/// the others changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Synced {
    pub(crate) table: &'static str,
    pub(crate) columns: &'static [&'static str],
}

impl Synced {
    /// The table is also the name of the kind of rows on the server.
    ///
    /// # Panics
    ///
    /// If a name has other characters than `a` to `z`, `0` to `9` and `_`. In a `const`, this is
    /// an error of the compiler.
    #[must_use]
    pub const fn new(table: &'static str, columns: &'static [&'static str]) -> Self {
        assert!(is_name(table), "a table needs a name with a-z, 0-9 and _");
        let mut i = 0;
        while i < columns.len() {
            assert!(
                is_name(columns[i]),
                "a column needs a name with a-z, 0-9 and _"
            );
            i += 1;
        }
        Self { table, columns }
    }

    /// A new row with this `id`. Give it a value for each column that needs one.
    pub fn insert(self, id: impl Into<Value>) -> Change {
        Change::new(self, Kind::Insert, id.into())
    }

    /// Changes the row with this `id`, if there is one.
    pub fn update(self, id: impl Into<Value>) -> Change {
        Change::new(self, Kind::Update, id.into())
    }

    /// The statements that remove the row, here and on the server. Put them into a transaction.
    #[must_use]
    pub fn delete(self, id: impl Into<Value>) -> Vec<Statement> {
        Change::new(self, Kind::Delete, id.into()).save()
    }

    pub(crate) fn has(self, column: &str) -> bool {
        self.columns.contains(&column)
    }
}

const fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !matches!(bytes[i], b'a'..=b'z' | b'0'..=b'9' | b'_') {
            return false;
        }
        i += 1;
    }
    !bytes.is_empty()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Insert,
    Update,
    Delete,
}

/// A new row or a changed one, from [`Synced::insert`] and [`Synced::update`].
///
/// It is [`Statement`]s in the end, with [`save`](Self::save). Put them into one transaction with
/// what belongs to it, such as a bill.
#[derive(Clone, PartialEq)]
#[must_use = "a change is only there after its statements are done"]
pub struct Change {
    synced: Synced,
    kind: Kind,
    id: Value,
    account: Option<String>,
    /// Each column with SQL for its new value.
    values: Vec<(&'static str, String)>,
    params: Vec<Value>,
}

impl Change {
    const fn new(synced: Synced, kind: Kind, id: Value) -> Self {
        Self {
            synced,
            kind,
            id,
            account: None,
            values: Vec::new(),
            params: Vec::new(),
        }
    }

    /// The new value of a column.
    ///
    /// # Panics
    ///
    /// If the [`Synced`] table doesn't have this column.
    pub fn set(mut self, column: &'static str, value: impl Into<Value>) -> Self {
        self.column(column, "?".into());
        self.params.push(value.into());
        self
    }

    /// The new value of a column, as SQL that can use the other columns of the row before the
    /// change: `.sql("stock", "stock - 1")`. It has no `?`, so never put text of the user into it.
    ///
    /// # Panics
    ///
    /// If the [`Synced`] table doesn't have this column.
    pub fn sql(mut self, column: &'static str, sql: &'static str) -> Self {
        self.column(column, format!("({sql})"));
        self
    }

    fn column(&mut self, column: &'static str, sql: String) {
        assert!(
            self.synced.has(column),
            "{column} is not a column of the synced table {}",
            self.synced.table
        );
        self.values.retain(|(name, _)| *name != column);
        self.values.push((column, sql));
    }

    /// Whose change it is, as with [`Job::account`](crate::Job::account).
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// The statements that change the row, and put the change into the outbox.
    #[must_use]
    pub fn save(self) -> Vec<Statement> {
        let Self {
            synced: Synced { table, .. },
            kind,
            id,
            account,
            values,
            mut params,
        } = self;
        if kind == Kind::Update && values.is_empty() {
            return Vec::new();
        }
        let names: Vec<&str> = values.iter().map(|(name, _)| *name).collect();
        let mut statements = Vec::new();
        match kind {
            Kind::Insert => {
                let columns = names.iter().map(|name| format!(", \"{name}\""));
                let sql = values.iter().map(|(_, sql)| format!(", {sql}"));
                let mut all = params![id.clone()];
                all.append(&mut params);
                statements.push(Statement::new(
                    format!(
                        "INSERT INTO \"{table}\" (id{}) VALUES (?{})",
                        columns.collect::<String>(),
                        sql.collect::<String>()
                    ),
                    all,
                ));
            }
            Kind::Update => {
                let set = values
                    .iter()
                    .map(|(name, sql)| format!("\"{name}\" = {sql}"));
                params.push(id.clone());
                statements.push(Statement::new(
                    format!(
                        "UPDATE \"{table}\" SET {} WHERE id = ?",
                        set.collect::<Vec<_>>().join(", ")
                    ),
                    params,
                ));
            }
            Kind::Delete => {
                statements.push(Statement::new(
                    format!("DELETE FROM \"{table}\" WHERE id = ?"),
                    params![id.clone()],
                ));
            }
        }
        // The time of the change, for the server to know which change of a field is the newest.
        statements.push(Statement::new(
            format!(
                "INSERT INTO everyrust_replica (account, clock)
                SELECT coalesce(?, ''), max({NOW}, coalesce(max(clock), 0) + 1)
                FROM everyrust_replica WHERE true
                ON CONFLICT (account) DO UPDATE SET clock = excluded.clock"
            ),
            params![account.clone()],
        ));
        // The job reads the row after the change, so that each value is made only once.
        let (body, from) = if kind == Kind::Delete {
            ("'deleted', json('true')".to_owned(), String::new())
        } else {
            let fields = names.iter().map(|name| format!("'{name}', \"{name}\""));
            let fields = fields.collect::<Vec<_>>().join(", ");
            (
                format!("'fields', json_object({fields})"),
                format!(" FROM \"{table}\" WHERE id = ?3"),
            )
        };
        statements.push(Statement::new(
            format!(
                "INSERT INTO everyrust_outbox (method, path, account, about, body)
                SELECT 'POST', '{PATH}', ?1, CAST(?3 AS TEXT),
                    json_object('kind', ?2, 'id', CAST(?3 AS TEXT), {body}, 'at',
                        (SELECT clock FROM everyrust_replica WHERE account = coalesce(?1, '')))
                {from}"
            ),
            params![account, table, id],
        ));
        statements
    }
}

/// Where a [`Change`] goes, and where the changes of the others come from.
pub const PATH: &str = "/changes";

/// The time on the device, in milliseconds since 1970, as SQL. It is the time when the statements
/// are done, and not when they were made.
const NOW: &str = "CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)";

/// Without the values, so that the data of a user never gets into a log.
impl fmt::Debug for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Change")
            .field("table", &self.synced.table)
            .finish_non_exhaustive()
    }
}
