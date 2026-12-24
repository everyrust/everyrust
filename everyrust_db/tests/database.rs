//! The requests of an app, answered by a real database.

use everyrust_core::{Command, Request, macros::effect};
use everyrust_db::{
    Database, DatabaseError, DatabaseOperation, Rows, Statement, Value, params,
    testing::TestDatabase,
};
use serde::Deserialize;

#[effect]
pub enum Effect {
    Database(DatabaseOperation),
}

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE product (
            id TEXT PRIMARY KEY, name TEXT, price REAL, stock INTEGER CHECK (stock >= 0),
            active INTEGER, photo BLOB, unit TEXT
        )",
        "CREATE TABLE bill (id TEXT PRIMARY KEY, product TEXT NOT NULL REFERENCES product (id))",
    ],
);

type Asked<T> = Command<Effect, Result<T, DatabaseError>>;

/// What the app gets.
fn ask<T: Send + 'static>(
    database: &TestDatabase,
    mut command: Asked<T>,
) -> Result<T, DatabaseError> {
    let Effect::Database(mut request) = command.effects().next().unwrap();
    let result = database.run(&request.operation);
    request.resolve(result).unwrap();
    command.events().next().unwrap()
}

fn execute(database: &TestDatabase, sql: &str, params: Vec<Value>) -> Result<u64, DatabaseError> {
    ask(database, SHOP.execute(sql, params).then_send(|r| r))
}

fn count(database: &TestDatabase, table: &str) -> Option<i64> {
    let sql = format!("SELECT count(*) FROM {table}");
    ask(database, SHOP.first(&sql, params![]).then_send(|r| r)).unwrap()
}

fn add_tea(database: &TestDatabase) {
    let sql = "INSERT INTO product VALUES (?, ?, ?, ?, ?, ?, ?)";
    let photo = vec![0_u8, 255];
    let tea = params!["t", "Tea; 'green'", 12.5, 1, true, photo, "Box"];
    assert_eq!(execute(database, sql, tea), Ok(1));
    let water = params!["w", None::<String>, 3, 0, false, None::<Vec<u8>>, "Bottle"];
    assert_eq!(execute(database, sql, water), Ok(1));
}

#[derive(Deserialize, Debug, PartialEq)]
enum Unit {
    Box,
    Bottle,
}

#[derive(Deserialize, Debug, PartialEq)]
struct Product {
    id: String,
    name: Option<String>,
    price: f64,
    stock: u32,
    active: bool,
    photo: Option<Vec<u8>>,
    unit: Unit,
}

#[test]
fn rows_become_the_types_of_the_app() {
    let database = TestDatabase::default();
    add_tea(&database);

    let all = SHOP.query("SELECT * FROM product ORDER BY id", params![]);
    let products: Vec<Product> = ask(&database, all.then_send(|r| r)).unwrap();
    assert_eq!(
        products,
        [
            Product {
                id: "t".into(),
                name: Some("Tea; 'green'".into()),
                price: 12.5,
                stock: 1,
                active: true,
                photo: Some(vec![0, 255]),
                unit: Unit::Box,
            },
            Product {
                id: "w".into(),
                name: None,
                price: 3.0,
                stock: 0,
                active: false,
                photo: None,
                unit: Unit::Bottle,
            },
        ]
    );

    let pairs = SHOP.query("SELECT id, stock FROM product ORDER BY id", params![]);
    let pairs: Vec<(String, i64)> = ask(&database, pairs.then_send(|r| r)).unwrap();
    assert_eq!(pairs, [("t".into(), 1), ("w".into(), 0)]);

    let names = SHOP.query("SELECT name FROM product ORDER BY id", params![]);
    let names: Vec<Option<String>> = ask(&database, names.then_send(|r| r)).unwrap();
    assert_eq!(names, [Some("Tea; 'green'".into()), None]);

    let none = SHOP.first("SELECT * FROM product WHERE id = ?", params!["x"]);
    let none: Option<Product> = ask(&database, none.then_send(|r| r)).unwrap();
    assert_eq!(none, None);
}

#[test]
fn a_row_that_does_not_fit_is_an_error() {
    let database = TestDatabase::default();
    add_tea(&database);
    let two = SHOP.query("SELECT id, name FROM product", params![]);
    let result: Result<Vec<String>, _> = ask(&database, two.then_send(|r| r));
    assert!(matches!(result, Err(DatabaseError::Row(_))), "{result:?}");
    let text = SHOP.query("SELECT id FROM product", params![]);
    let result: Result<Vec<i64>, _> = ask(&database, text.then_send(|r| r));
    assert!(matches!(result, Err(DatabaseError::Row(_))), "{result:?}");
}

#[test]
fn a_transaction_is_done_all_or_not_at_all() {
    let sell = |bill: &str| {
        SHOP.transaction([
            Statement::new("INSERT INTO bill VALUES (?, 't')", params![bill]),
            Statement::new(
                "UPDATE product SET stock = stock - 1 WHERE id = 't'",
                params![],
            ),
        ])
        .then_send(|r| r)
    };
    let database = TestDatabase::default();
    add_tea(&database);
    assert_eq!(ask(&database, sell("a")), Ok(vec![1, 1]));
    assert_eq!(count(&database, "bill"), Some(1));

    // None left, so there must be no bill either.
    let result = ask(&database, sell("b"));
    assert!(
        matches!(result, Err(DatabaseError::Constraint(_))),
        "{result:?}"
    );
    assert_eq!(count(&database, "bill"), Some(1));

    // The database can still be used.
    execute(&database, "UPDATE product SET stock = 5", params![]).unwrap();
    assert_eq!(ask(&database, sell("b")), Ok(vec![1, 1]));
}

#[test]
fn foreign_keys_are_on() {
    let database = TestDatabase::default();
    let result = execute(&database, "INSERT INTO bill VALUES ('a', 'x')", params![]);
    assert!(
        matches!(result, Err(DatabaseError::Constraint(_))),
        "{result:?}"
    );
}

#[test]
fn only_new_migrations_are_done_and_a_table_can_be_replaced() {
    const NEXT: Database = Database::new(
        "shop",
        &[
            "CREATE TABLE a (id INTEGER PRIMARY KEY)",
            "CREATE TABLE b (a INTEGER REFERENCES a (id) ON DELETE CASCADE)",
            "CREATE TABLE new_a (id INTEGER PRIMARY KEY, name TEXT)",
            "INSERT INTO new_a SELECT id, 'old' FROM a",
            "DROP TABLE a",
            "ALTER TABLE new_a RENAME TO a",
        ],
    );
    const FIRST: Database = Database::new(
        "shop",
        &[
            "CREATE TABLE a (id INTEGER PRIMARY KEY)",
            "CREATE TABLE b (a INTEGER REFERENCES a (id) ON DELETE CASCADE)",
        ],
    );
    const BROKEN: Database = Database::new(
        "shop",
        &[
            "CREATE TABLE a (id INTEGER PRIMARY KEY)",
            "CREATE TABLE b (a INTEGER REFERENCES a (id) ON DELETE CASCADE)",
            "CREATE TABLE c (id INTEGER)",
            "DELETE FROM a",
        ],
    );
    let database = TestDatabase::default();
    for sql in ["INSERT INTO a VALUES (1)", "INSERT INTO b VALUES (1)"] {
        ask(&database, FIRST.execute(sql, params![]).then_send(|r| r)).unwrap();
    }

    // It would leave a row in `b` without its row in `a`, so nothing changes.
    let broken = BROKEN.first::<i64, _, _>("SELECT 1", params![]);
    let result = ask(&database, broken.then_send(|r| r));
    assert!(
        matches!(result, Err(DatabaseError::Constraint(_))),
        "{result:?}"
    );

    let rows = NEXT.query("SELECT name FROM a JOIN b ON b.a = a.id", params![]);
    let rows: Vec<String> = ask(&database, rows.then_send(|r| r)).unwrap();
    assert_eq!(rows, ["old"]);

    // The user went back to an older version of the app.
    let result = ask(
        &database,
        FIRST.execute("DELETE FROM a", params![]).then_send(|r| r),
    );
    let Err(DatabaseError::Failed(message)) = result else {
        panic!("{result:?}")
    };
    assert!(message.contains("newer version"));
}

#[test]
fn a_mistake_in_the_sql_changes_nothing() {
    let database = TestDatabase::default();
    add_tea(&database);
    for sql in [
        "DELETE FROM product; SELECT 1",
        "COMMIT",
        "",
        "DELETE FRM a",
    ] {
        let result = execute(&database, sql, params![]);
        assert!(
            matches!(result, Err(DatabaseError::Failed(_))),
            "{sql}: {result:?}"
        );
    }
    assert_eq!(count(&database, "product"), Some(2));
}

#[test]
fn only_the_rows_of_the_statement_count() {
    let database = TestDatabase::default();
    add_tea(&database);
    assert_eq!(
        execute(&database, "SELECT * FROM product", params![]),
        Ok(0)
    );
    assert_eq!(execute(&database, "DELETE FROM product", params![]), Ok(2));
    assert_eq!(execute(&database, "DELETE FROM product", params![]), Ok(0));
}

#[test]
fn the_data_of_a_user_is_not_in_the_debug_text() {
    let statement = Statement::new("SELECT ?", params!["secret"]);
    assert_eq!(
        format!("{statement:?}"),
        r#"Statement { sql: "SELECT ?", .. }"#
    );
    let rows = Rows {
        columns: vec!["name".into()],
        rows: vec![params!["secret"]],
        changed: 0,
    };
    assert_eq!(
        format!("{rows:?}"),
        r#"Rows { columns: ["name"], rows: 1, changed: 0 }"#
    );
}

#[test]
fn values_keep_their_type_in_json() {
    let values = params![i64::MAX, 5.0, "ཀ", vec![0_u8, 255], None::<i64>, f64::NAN];
    let json = serde_json::to_string(&values).unwrap();
    assert_eq!(
        json,
        r#"[{"integer":9223372036854775807},{"real":5.0},{"text":"ཀ"},{"blob":"AP8="},"null","null"]"#
    );
    assert_eq!(serde_json::from_str::<Vec<Value>>(&json).unwrap(), values);
}

// The type in the signature of a command.
const _: fn(Request<DatabaseOperation>) -> Effect = Effect::from;
