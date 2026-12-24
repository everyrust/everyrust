//! What the shop sells, and what the customer wants. Nothing here is about the UI.

use everyrust_ui::ImageSource;
use serde::{Deserialize, Serialize};

pub struct Tea {
    /// Never change it, because the carts and orders on people's devices have it.
    pub id: &'static str,
    pub name: &'static str,
    pub origin: &'static str,
    pub about: &'static str,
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
        about: "Strong and a little sweet, with a smell of malt. Good with milk. \
                Four minutes in boiling water.",
        cents: 850,
        image: include_bytes!("../assets/black.png"),
    },
    Tea {
        id: "green",
        name: "Spring green",
        origin: "Uji, Japan",
        about: "Fresh and grassy, from the first leaves of the year. Two minutes in \
                water of 75 °C.",
        cents: 1200,
        image: include_bytes!("../assets/green.png"),
    },
    Tea {
        id: "butter",
        name: "Butter tea",
        origin: "Paro, Bhutan",
        about: "Pressed leaves for suja, the salty tea with butter that keeps you warm. \
                Boil it for ten minutes, and churn it with butter and salt.",
        cents: 990,
        image: include_bytes!("../assets/butter.png"),
    },
    Tea {
        id: "mint",
        name: "Garden mint",
        origin: "Meknes, Morocco",
        about: "Whole mint leaves without caffeine. Five minutes in boiling water.",
        cents: 600,
        image: include_bytes!("../assets/mint.png"),
    },
    Tea {
        id: "hibiscus",
        name: "Red hibiscus",
        origin: "Aswan, Egypt",
        about: "Sour like a berry, and as red as it looks. Also good with ice.",
        cents: 725,
        image: include_bytes!("../assets/hibiscus.png"),
    },
    Tea {
        id: "white",
        name: "Silver needle",
        origin: "Fuding, China",
        about: "Only buds, dried in the sun. Soft and light, with a taste of melon. \
                Three minutes in water of 80 °C.",
        cents: 2450,
        image: include_bytes!("../assets/white.png"),
    },
];

pub fn tea(id: &str) -> Option<&'static Tea> {
    TEAS.iter().find(|tea| tea.id == id)
}

/// The teas with this text in the name or the origin.
pub fn search(text: &str) -> impl Iterator<Item = &'static Tea> {
    let text = text.trim().to_lowercase();
    TEAS.iter().filter(move |tea| {
        tea.name.to_lowercase().contains(&text) || tea.origin.to_lowercase().contains(&text)
    })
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

    pub fn add(&mut self, id: &str) {
        match self.lines.iter_mut().find(|line| line.tea == id) {
            Some(line) => line.count = (line.count + 1).min(MOST),
            None => self.lines.push(Line {
                tea: id.into(),
                count: 1,
            }),
        }
    }

    /// Takes one pack out, but never the last one.
    pub fn take(&mut self, id: &str) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.tea == id) {
            line.count = line.count.saturating_sub(1).max(1);
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.lines.retain(|line| line.tea != id);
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
}

/// What is wrong with the texts of a [`Customer`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Problems {
    pub name: Option<&'static str>,
    pub email: Option<&'static str>,
    pub address: Option<&'static str>,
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
    pub cents: u32,
}

/// What is kept on the device.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    pub cart: Cart,
    /// For the next order.
    pub customer: Customer,
    /// The newest is the first.
    pub orders: Vec<Order>,
}

impl Saved {
    /// Turns the cart into an order.
    pub fn order(&mut self, gift: Option<String>) -> &Order {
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
        };
        self.orders.insert(0, order);
        &self.orders[0]
    }
}
