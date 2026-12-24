//! The tables of the shop, and everything that the app asks them.

use everyrust_core::Command;
use everyrust_sync::{Job, Outbox, Report, Sender, Sent, Server, discard};
use everyrust_ui::{DatabaseError, prelude::*};
use serde::Deserialize;

const SHOP: Database = Database::new(
    "shop",
    &[
        "CREATE TABLE product (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            cents INTEGER NOT NULL,
            stock INTEGER NOT NULL CHECK (stock >= 0)
        )",
        "CREATE TABLE bill (
            id TEXT PRIMARY KEY,
            number INTEGER NOT NULL UNIQUE,
            product INTEGER NOT NULL REFERENCES product (id),
            cents INTEGER NOT NULL,
            -- The number that the server gave to it, when it has the bill.
            receipt INTEGER
        )",
        // An example needs something to sell. A real shop gets this from its server.
        "WITH RECURSIVE
            number (n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM number WHERE n < 9999),
            brand (b, brand) AS (VALUES
                (0, 'Druk'), (1, 'Tashi'), (2, 'Himalaya'), (3, 'Paro'), (4, 'Bumthang'),
                (5, 'Karma'), (6, 'Lotus'), (7, 'Raven'), (8, 'Punakha'), (9, 'Zorig')),
            good (g, good) AS (VALUES
                (0, 'red rice'), (1, 'butter tea'), (2, 'honey'), (3, 'chilli paste'),
                (4, 'noodles'), (5, 'soap'), (6, 'biscuits'), (7, 'cheese'),
                (8, 'apple juice'), (9, 'candles'))
        INSERT INTO product (id, name, cents, stock)
        SELECT n + 1, brand || ' ' || good || ' ' || (n / 100 + 1),
            500 + n * 37 % 9500, 1 + n * 7 % 20
        FROM number JOIN brand ON b = n % 10 JOIN good ON g = n / 10 % 10",
        everyrust_sync::TABLE,
    ],
);

/// The bills that the server doesn't have yet.
const OUTBOX: Outbox = Outbox::new(SHOP).on_sent(keep_receipt);

/// The one in `server`, on the computer. A real one needs `https`.
const SERVER: &str = "http://127.0.0.1:8787";

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub cents: i64,
    pub stock: i64,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Bill {
    pub number: i64,
    pub name: String,
    pub cents: i64,
    /// The number from the server, when it has the bill.
    pub receipt: Option<i64>,
    /// The job that sends the bill, until the server has it.
    pub job: Option<String>,
    /// Why the server did not take it.
    pub error: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    pub products: u32,
    pub bills: u32,
    /// The bills that the server doesn't have yet.
    pub waiting: u32,
    pub cents: i64,
}

pub fn search<Event: Send + 'static>(
    text: &str,
    done: fn(Result<Vec<Product>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    SHOP.query(
        "SELECT id, name, cents, stock FROM product
        WHERE instr(lower(name), lower(?)) ORDER BY id LIMIT 50",
        params![text.trim()],
    )
    .then_send(done)
}

pub fn bills<Event: Send + 'static>(
    done: fn(Result<Vec<Bill>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    SHOP.query(
        "SELECT number, name, bill.cents, receipt, key AS job, error
        FROM bill JOIN product ON product.id = product
        LEFT JOIN everyrust_outbox ON about = bill.id
        ORDER BY number DESC LIMIT 50",
        params![],
    )
    .then_send(done)
}

pub fn totals<Event: Send + 'static>(
    done: fn(Result<Option<Totals>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    SHOP.first(
        "SELECT (SELECT count(*) FROM product) AS products, count(*) AS bills,
            count(*) FILTER (WHERE receipt IS NULL) AS waiting, coalesce(sum(cents), 0) AS cents
        FROM bill",
        params![],
    )
    .then_send(done)
}

/// Writes the bill, takes one from the stock and puts the bill into the outbox: all or nothing.
pub fn sell<Event: Send + 'static>(
    product: i64,
    done: fn(Result<Vec<u64>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    SHOP.transaction([
        Statement::new(
            "INSERT INTO bill (id, number, product, cents)
            SELECT lower(hex(randomblob(16))), (SELECT coalesce(max(number), 0) + 1 FROM bill),
                id, cents
            FROM product WHERE id = ?",
            params![product],
        ),
        // Fails if there is none left, because of the rule in the table.
        Statement::new(
            "UPDATE product SET stock = stock - 1 WHERE id = ?",
            params![product],
        ),
        Job::post("/bills").save_rows(
            "SELECT id, json_object('id', id, 'product', product, 'cents', cents)
            FROM bill ORDER BY number DESC LIMIT 1",
            params![],
        ),
    ])
    .then_send(done)
}

/// Sends the bills that wait, if the server can be reached.
pub fn send<Event: Send + 'static>(
    sender: &Sender,
    done: fn(Report) -> Event,
) -> Command<UiEffect, Event> {
    sender.send(OUTBOX, Server::new(SERVER), done)
}

fn keep_receipt(sent: &Sent) -> Vec<Statement> {
    #[derive(Deserialize)]
    struct Answer {
        receipt: i64,
    }
    let receipt = sent.json().map(|answer: Answer| answer.receipt);
    vec![Statement::new(
        "UPDATE bill SET receipt = ? WHERE id = ?",
        params![receipt, sent.about.clone()],
    )]
}

/// Puts a bill that the server did not take back into the line.
pub fn retry<Event: Send + 'static>(
    job: &str,
    done: fn(Result<Vec<u64>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    SHOP.transaction([everyrust_sync::retry(job)])
        .then_send(done)
}

/// As if the bill was never written.
pub fn undo<Event: Send + 'static>(
    job: &str,
    done: fn(Result<Vec<u64>, DatabaseError>) -> Event,
) -> Command<UiEffect, Event> {
    let bill = "(SELECT about FROM everyrust_outbox WHERE key = ?)";
    SHOP.transaction([
        Statement::new(
            format!(
                "UPDATE product SET stock = stock + 1
                WHERE id = (SELECT product FROM bill WHERE id = {bill})"
            ),
            params![job],
        ),
        Statement::new(format!("DELETE FROM bill WHERE id = {bill}"), params![job]),
        discard(job),
    ])
    .then_send(done)
}
