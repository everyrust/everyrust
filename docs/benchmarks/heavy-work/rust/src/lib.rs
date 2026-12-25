use serde::{Deserialize, Serialize};
use std::{collections::HashMap, hint::black_box, sync::OnceLock};

#[derive(Clone, Serialize, Deserialize)]
struct Sale {
    id: i64,
    product: i64,
    name: String,
    quantity: i64,
    cents: i64,
}

struct Random(u32);
impl Random {
    fn next(&mut self, limit: u32) -> i64 {
        self.0 = ((u64::from(self.0) * 1_103_515_245 + 12_345) & 0x7fff_ffff) as u32;
        i64::from((self.0 >> 8) % limit)
    }
}
const WORDS: [&str; 8] = [
    "Green", "Black", "Mint", "Butter", "Lemon", "Ginger", "Red", "Honey",
];
const KINDS: [&str; 5] = ["Tea", "Rice", "Soap", "Biscuit", "Oil"];

fn sales(count: i64) -> Vec<Sale> {
    let mut r = Random(42);
    (0..count)
        .map(|id| {
            let product = r.next(10_000);
            let name = format!(
                "{} {} {product}",
                WORDS[(product % 8) as usize],
                KINDS[(product % 5) as usize]
            );
            Sale {
                id,
                product,
                name,
                quantity: r.next(9) + 1,
                cents: r.next(100_000) + 1,
            }
        })
        .collect()
}
struct Data {
    sales: Vec<Sale>,
    json: Vec<u8>,
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let sales = sales(500_000);
        let json = serde_json::to_vec(&sales[..100_000]).unwrap();
        Data { sales, json }
    })
}

/// Totals with 5% tax for each product, and the best 100.
fn report(sales: &[Sale]) -> i64 {
    let mut totals: HashMap<i64, i64> = HashMap::new();
    for s in sales {
        let net = s.quantity * s.cents;
        *totals.entry(s.product).or_default() += net + (net * 5 + 50) / 100;
    }
    let mut best: Vec<(i64, i64)> = totals.into_iter().collect();
    best.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    best.iter()
        .take(100)
        .enumerate()
        .map(|(i, (p, t))| (i as i64 + 1) * (p + t))
        .sum()
}
fn sort(sales: &[Sale]) -> i64 {
    let mut list: Vec<&Sale> = sales.iter().collect();
    list.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(b.cents.cmp(&a.cents))
            .then(a.id.cmp(&b.id))
    });
    list.iter()
        .step_by(1000)
        .enumerate()
        .map(|(i, s)| (i as i64 + 1) * s.id)
        .sum()
}
fn parse(json: &[u8]) -> i64 {
    let list: Vec<Sale> = serde_json::from_slice(json).unwrap();
    list.iter()
        .map(|s| s.cents * s.quantity + s.name.len() as i64)
        .sum()
}
fn search(sales: &[Sale], text: &str) -> i64 {
    let text = text.to_lowercase();
    sales
        .iter()
        .filter(|s| s.name.to_lowercase().contains(&text))
        .map(|s| s.id)
        .sum()
}
fn numbers() -> i64 {
    let (size, mut total) = (400, 0);
    for y in 0..size {
        for x in 0..size {
            let (cx, cy) = (
                f64::from(x) / f64::from(size) * 3.0 - 2.0,
                f64::from(y) / f64::from(size) * 2.0 - 1.0,
            );
            let (mut a, mut b, mut n) = (0.0, 0.0, 0);
            while a * a + b * b <= 4.0 && n < 200 {
                let t = a * a - b * b + cx;
                b = 2.0 * a * b + cy;
                a = t;
                n += 1;
            }
            total += n;
        }
    }
    total
}
#[unsafe(no_mangle)]
pub extern "C" fn json_len() -> i64 {
    data().json.len() as i64
}
#[unsafe(no_mangle)]
pub extern "C" fn json_ptr() -> *const u8 {
    data().json.as_ptr()
}
#[unsafe(no_mangle)]
pub extern "C" fn run(job: i64) -> i64 {
    let d = data();
    match job {
        0 => report(black_box(&d.sales)),
        1 => sort(black_box(&d.sales)),
        2 => parse(black_box(&d.json)),
        3 => search(black_box(&d.sales), black_box("mint tea")),
        _ => black_box(numbers()),
    }
}
