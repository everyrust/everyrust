//! A small server for the shop, to try it on this computer. It forgets everything when it stops.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

/// The shop can't know that the server has stopped selling it.
const NOT_SOLD_ANY_MORE: i64 = 3;

#[derive(Default)]
struct Books {
    bills: Vec<Bill>,
    /// The answer to each `Idempotency-Key`. A real server keeps this in its database, and
    /// writes it in the same transaction as the bill.
    answers: HashMap<String, Receipt>,
}

#[derive(Deserialize, Serialize, Clone)]
struct Bill {
    id: String,
    product: i64,
    cents: i64,
}

#[derive(Serialize, Clone, Copy)]
struct Receipt {
    receipt: usize,
}

type Shared = Arc<Mutex<Books>>;

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let app = Router::new()
        .route("/bills", get(list).post(add))
        .with_state(Shared::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8787").await?;
    println!("The bills are at http://{}/bills", listener.local_addr()?);
    axum::serve(listener, app).await
}

async fn list(State(books): State<Shared>) -> Json<Vec<Bill>> {
    Json(books.lock().unwrap().bills.clone())
}

async fn add(
    State(books): State<Shared>,
    headers: HeaderMap,
    Json(bill): Json<Bill>,
) -> Result<(StatusCode, Json<Receipt>), (StatusCode, &'static str)> {
    let key = headers
        .get("Idempotency-Key")
        .and_then(|key| key.to_str().ok());
    let key = key.ok_or((StatusCode::BAD_REQUEST, "The key is missing"))?;
    let mut books = books.lock().unwrap();
    if let Some(receipt) = books.answers.get(key) {
        println!("Got bill {} again", bill.id);
        return Ok((StatusCode::CREATED, Json(*receipt)));
    }
    if bill.product == NOT_SOLD_ANY_MORE {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "This is not sold any more",
        ));
    }
    println!("Got bill {}", bill.id);
    books.bills.push(bill);
    let receipt = Receipt {
        receipt: 1000 + books.bills.len(),
    };
    books.answers.insert(key.to_owned(), receipt);
    Ok((StatusCode::CREATED, Json(receipt)))
}
