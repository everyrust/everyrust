# Database

Keeps the data of an app on the device, in SQLite. Apps can search it, and work without a
connection.

```rust
use everyrust_core::{Command, Request, macros::effect, render::RenderOperation};
use everyrust_db::{Database, DatabaseError, DatabaseOperation, Statement, params};
use serde::Deserialize;

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE product (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            stock INTEGER NOT NULL CHECK (stock >= 0)
        ) STRICT",
        // Added in a later version of the app.
        "CREATE INDEX product_name ON product (name)",
    ],
);

#[derive(Deserialize)]
struct Product {
    id: String,
    name: String,
    stock: u32,
}

enum Event {
    Found(Result<Vec<Product>, DatabaseError>),
    Sold(Result<Vec<u64>, DatabaseError>),
}

# #[effect]
# pub enum Effect { Render(RenderOperation), Database(DatabaseOperation) }
fn search(text: &str) -> Command<Effect, Event> {
    SHOP.query(
        "SELECT * FROM product WHERE name LIKE '%' || ? || '%' ORDER BY name LIMIT 50",
        params![text],
    )
    .then_send(Event::Found)
}

/// Both or none of them, also if the phone turns off in between.
fn sell(bill: &str, product: &str) -> Command<Effect, Event> {
    SHOP.transaction([
        // If there is none left, this breaks the rule of the table.
        Statement::new("UPDATE product SET stock = stock - 1 WHERE id = ?", params![product]),
        Statement::new("INSERT INTO bill (id, product) VALUES (?, ?)", params![bill, product]),
    ])
    .then_send(Event::Sold)
}
```

With `everyrust_ui`, it is `everyrust_ui::Database` and the platforms already have what it needs.

- **Migrations** make the tables. Each is one statement. Add new ones at the end, and never change
  or remove one that a user has.
- **Values** go in `params!`, and never into the text of the SQL.
- **Rows** become structs with a field for each column, tuples, or the value itself if there is one
  column. `Option` is for `NULL`, `bool` for 0 and 1, `Vec<u8>` for a `BLOB`, and an enum without
  fields for its name.
- **`changed`** and the results of `execute` count the rows of the statement itself, without those
  of triggers.
- Foreign keys are on. What is saved stays saved, even if the battery runs out right after it.
- The file is not encrypted by Everyrust, and can be part of the device's backup. Keep passwords
  and tokens in `SecureStorage`.

## Tests

With the feature `testing`, `everyrust_db::testing::TestDatabase` runs the SQL of your app in
`cargo test`, without a phone.
