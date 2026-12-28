//! What the shop sells, and what the customer wants. Nothing here is about the UI.

use std::ops::RangeInclusive;

use everyrust_ui::{Date, ImageSource, Time};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Black,
    Green,
    White,
    Herbal,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Black, Self::Green, Self::White, Self::Herbal];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Black => "Black",
            Self::Green => "Green",
            Self::White => "White",
            Self::Herbal => "Herbal",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Featured,
    Cheapest,
    Name,
}

impl Sort {
    pub const ALL: [Self; 3] = [Self::Featured, Self::Cheapest, Self::Name];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Featured => "Featured",
            Self::Cheapest => "Lowest price",
            Self::Name => "Name",
        }
    }
}

/// Which teas the customer wants to see.
#[derive(Debug, Default)]
pub struct Filter {
    /// In the name or the origin.
    pub text: String,
    /// Empty for all kinds.
    pub kinds: Vec<Kind>,
    pub sort: Sort,
}

impl Filter {
    /// What is chosen, apart from the text. `None` if that is nothing.
    pub fn summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.kinds.is_empty() {
            let names: Vec<_> = self.kinds.iter().map(|kind| kind.name()).collect();
            parts.push(names.join(", "));
        }
        if self.sort != Sort::default() {
            parts.push(format!("Sorted by {}", self.sort.name().to_lowercase()));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    pub fn teas(&self) -> Vec<&'static Tea> {
        let text = self.text.trim().to_lowercase();
        let mut teas: Vec<_> = TEAS
            .iter()
            .filter(|tea| self.kinds.is_empty() || self.kinds.contains(&tea.kind))
            .filter(|tea| {
                tea.name.to_lowercase().contains(&text) || tea.origin.to_lowercase().contains(&text)
            })
            .collect();
        match self.sort {
            Sort::Featured => {}
            Sort::Cheapest => teas.sort_by_key(|tea| tea.cents),
            Sort::Name => teas.sort_by_key(|tea| tea.name),
        }
        teas
    }
}

/// Where the shop often sends tea. The customer can write another town.
pub const TOWNS: [&str; 12] = [
    "Bumthang",
    "Gelephu",
    "Haa",
    "Lhuentse",
    "Mongar",
    "Paro",
    "Phuentsholing",
    "Punakha",
    "Samdrup Jongkhar",
    "Thimphu",
    "Trashigang",
    "Trongsa",
];

pub struct Tea {
    /// Never change it, because the carts and orders on people's devices have it.
    pub id: &'static str,
    pub name: &'static str,
    pub origin: &'static str,
    /// Where the origin is, as latitude and longitude.
    pub place: (f64, f64),
    pub about: &'static str,
    pub kind: Kind,
    pub brewing: &'static str,
    pub contents: &'static str,
    /// For 100 grams.
    pub cents: u32,
    image: &'static [u8],
}

impl Tea {
    pub fn image(&self) -> ImageSource {
        ImageSource::Embedded(self.image)
    }
}

pub static TEAS: [Tea; 6] = [
    Tea {
        id: "black",
        name: "Mountain black",
        origin: "Assam, India",
        place: (26.75, 94.22),
        about: "Strong and a little sweet, with a smell of malt. Good with milk.",
        kind: Kind::Black,
        brewing: "Four minutes in boiling water.",
        contents: "Whole black leaves. A lot of caffeine.",
        cents: 850,
        image: include_bytes!("../assets/black.png"),
    },
    Tea {
        id: "green",
        name: "Spring green",
        origin: "Uji, Japan",
        place: (34.88, 135.80),
        about: "Fresh and grassy, from the first leaves of the year.",
        kind: Kind::Green,
        brewing: "Two minutes in water of 75 °C. Hotter water makes it bitter.",
        contents: "Steamed green leaves. Some caffeine.",
        cents: 1200,
        image: include_bytes!("../assets/green.png"),
    },
    Tea {
        id: "butter",
        name: "Butter tea",
        origin: "Paro, Bhutan",
        place: (27.43, 89.41),
        about: "Pressed leaves for suja, the salty tea with butter that keeps you warm.",
        kind: Kind::Black,
        brewing: "Boil it for ten minutes, and churn it with butter and salt.",
        contents: "Pressed dark leaves. A lot of caffeine. Butter and salt are not in the pack.",
        cents: 990,
        image: include_bytes!("../assets/butter.png"),
    },
    Tea {
        id: "mint",
        name: "Garden mint",
        origin: "Meknes, Morocco",
        place: (33.90, -5.55),
        about: "Whole mint leaves, as fresh as from the garden.",
        kind: Kind::Herbal,
        brewing: "Five minutes in boiling water.",
        contents: "Dried mint leaves. No caffeine.",
        cents: 600,
        image: include_bytes!("../assets/mint.png"),
    },
    Tea {
        id: "hibiscus",
        name: "Red hibiscus",
        origin: "Aswan, Egypt",
        place: (24.09, 32.90),
        about: "Sour like a berry, and as red as it looks. Also good with ice.",
        kind: Kind::Herbal,
        brewing: "Six minutes in boiling water. For ice tea, let it get cold first.",
        contents: "Dried hibiscus flowers. No caffeine.",
        cents: 725,
        image: include_bytes!("../assets/hibiscus.png"),
    },
    Tea {
        id: "white",
        name: "Silver needle",
        origin: "Fuding, China",
        place: (27.32, 120.20),
        about: "Only buds, dried in the sun. Soft and light, with a taste of melon.",
        kind: Kind::White,
        brewing: "Three minutes in water of 80 °C.",
        contents: "White tea buds. A little caffeine.",
        cents: 2450,
        image: include_bytes!("../assets/white.png"),
    },
];

pub fn tea(id: &str) -> Option<&'static Tea> {
    TEAS.iter().find(|tea| tea.id == id)
}

pub fn price(cents: u32) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Some packs of one tea.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub tea: String,
    pub count: u32,
}

/// The most packs of one tea in an order.
pub const MOST: u32 = 20;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cart {
    lines: Vec<Line>,
}

impl Cart {
    /// The teas that the shop still sells, with how many of each.
    pub fn teas(&self) -> impl Iterator<Item = (&'static Tea, u32)> {
        self.lines
            .iter()
            .filter_map(|line| Some((tea(&line.tea)?, line.count)))
    }

    pub fn is_empty(&self) -> bool {
        self.teas().next().is_none()
    }

    pub fn count(&self) -> u32 {
        self.teas().map(|(_, count)| count).sum()
    }

    pub fn count_of(&self, id: &str) -> u32 {
        self.teas()
            .find(|(tea, _)| tea.id == id)
            .map_or(0, |(_, count)| count)
    }

    pub fn total(&self) -> u32 {
        self.teas().map(|(tea, count)| tea.cents * count).sum()
    }

    pub fn add(&mut self, id: &str, count: u32) {
        match self.lines.iter_mut().find(|line| line.tea == id) {
            Some(line) => line.count = (line.count + count).min(MOST),
            None => self.lines.push(Line {
                tea: id.into(),
                count: count.min(MOST),
            }),
        }
    }

    /// Changes how many packs there are, but never takes out the last one.
    pub fn set_count(&mut self, id: &str, count: u32) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.tea == id) {
            line.count = count.clamp(1, MOST);
        }
    }

    /// Gives what [`Cart::restore`] needs.
    pub fn remove(&mut self, id: &str) -> Option<(usize, Line)> {
        let index = self.lines.iter().position(|line| line.tea == id)?;
        Some((index, self.lines.remove(index)))
    }

    /// Puts a tea back in its place.
    pub fn restore(&mut self, index: usize, line: Line) {
        if self.lines.iter().any(|other| other.tea == line.tea) {
            // The user has added it again since.
            self.add(&line.tea, line.count);
        } else {
            self.lines.insert(index.min(self.lines.len()), line);
        }
    }
}

/// Who gets the order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Customer {
    pub name: String,
    /// Not in data from before the form had it.
    #[serde(default)]
    pub email: String,
    pub address: String,
    /// Not in data from before the form had it.
    #[serde(default)]
    pub town: String,
}

/// What is wrong with the texts of a [`Customer`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Problems {
    pub name: Option<&'static str>,
    pub email: Option<&'static str>,
    pub address: Option<&'static str>,
    pub town: Option<&'static str>,
}

impl Customer {
    pub fn problems(&self) -> Problems {
        let missing = |text: &str, problem| text.trim().is_empty().then_some(problem);
        // Only finds typing mistakes. Whether an address exists shows when it gets mail.
        let is_email = |text: &str| {
            text.split_once('@').is_some_and(|(name, domain)| {
                !name.is_empty() && domain.contains('.') && !text.contains(char::is_whitespace)
            })
        };
        let email = self.email.trim();
        Problems {
            name: missing(&self.name, "Write your name"),
            email: missing(email, "Write your email")
                .or_else(|| (!is_email(email)).then_some("Write it like name@example.com")),
            address: missing(&self.address, "Write where the tea should go"),
            town: missing(&self.town, "Write your town"),
        }
    }
}

/// An order keeps its texts and its total, because teas and prices change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub number: u32,
    pub customer: Customer,
    pub gift: Option<String>,
    pub packs: Vec<String>,
    /// To order the same again. Empty in data from before the shop had that.
    #[serde(default)]
    pub lines: Vec<Line>,
    pub cents: u32,
    /// Not in data from before the form had it.
    #[serde(default)]
    pub delivery: Option<Date>,
}

/// When to remind of a delivery.
pub const MORNING: Time = Time::new(9, 0).unwrap();

/// The days on which an order from today can arrive.
pub fn delivery_days(today: Date) -> RangeInclusive<Date> {
    today.add_days(1)..=today.add_days(30)
}

/// What is kept on the device.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    pub cart: Cart,
    /// For the next order.
    pub customer: Customer,
    /// The newest is the first.
    pub orders: Vec<Order>,
    /// Whether the user has to unlock the orders.
    #[serde(default)]
    pub is_locked: bool,
}

impl Saved {
    /// Turns the cart into an order.
    pub fn order(&mut self, gift: Option<String>, delivery: Date) -> &Order {
        let cart = std::mem::take(&mut self.cart);
        let order = Order {
            number: self.orders.first().map_or(1, |order| order.number + 1),
            customer: self.customer.clone(),
            gift,
            packs: cart
                .teas()
                .map(|(tea, count)| format!("{count} × {}", tea.name))
                .collect(),
            cents: cart.total(),
            lines: cart.lines,
            delivery: Some(delivery),
        };
        self.orders.insert(0, order);
        &self.orders[0]
    }

    /// The orders as a file, which [`add_copy`](Self::add_copy) reads.
    pub fn copy(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(&self.orders).expect("it has only types that JSON supports")
    }

    /// Adds the orders of a file, but none with a number that is there already. Says how many it
    /// added, or `None` if this is not a file with orders.
    pub fn add_copy(&mut self, file: &[u8]) -> Option<usize> {
        let orders: Vec<Order> = serde_json::from_slice(file).ok()?;
        let before = self.orders.len();
        for order in orders {
            if self.orders.iter().all(|old| old.number != order.number) {
                self.orders.push(order);
            }
        }
        self.orders
            .sort_by_key(|order| std::cmp::Reverse(order.number));
        Some(self.orders.len() - before)
    }

    /// Puts the teas of an order in the cart, and says whether the shop still sells any.
    pub fn repeat(&mut self, number: u32) -> bool {
        let Some(order) = self.orders.iter().find(|order| order.number == number) else {
            return false;
        };
        let mut is_sold = false;
        for line in order.lines.iter().filter(|line| tea(&line.tea).is_some()) {
            self.cart.add(&line.tea, line.count);
            is_sold = true;
        }
        is_sold
    }
}
