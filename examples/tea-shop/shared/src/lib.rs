//! A tea shop: a list, a cart that is kept on the device, and orders.
//!
//! It is an example, so an order is only saved on the device. `shop.rs` has the rules,
//! `theme.rs` the look, `ui` the app's own widgets, and `screens` what it shows.

mod screens;
mod shop;
mod theme;
mod ui;

use everyrust_core::{App, Command, render::render};
use everyrust_ui::{prelude::*, storage::DataResult};

use shop::{Problems, Saved};

everyrust_ui::export_app!(
    TeaShop,
    start = Event::Started,
    width = Event::WidthChanged,
    theme = theme::theme()
);

#[derive(Default)]
pub struct TeaShop;

/// What the app knows.
#[derive(Default)]
pub struct Model {
    width: Width,
    tab: usize,
    /// `None` until it is loaded. It can't be changed before that, so a save never
    /// replaces something that was not read.
    saved: Option<Saved>,
    problem: Option<String>,
    search: String,
    /// The id of the tea that is open.
    open: Option<String>,
    /// The order form, if it is open.
    form: Option<Form>,
    question: Option<Question>,
}

#[derive(Default)]
pub struct Form {
    is_gift: bool,
    message: String,
    /// Show what is missing, after the first try.
    is_checked: bool,
}

pub enum Question {
    Ordered(u32),
    EmptyCart,
}

pub const CART: usize = 1;
pub const ORDERS: usize = 2;

/// What can happen.
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    WidthChanged(Width),
    Loaded(DataResult),
    Saved(DataResult),
    TabSelected(usize),
    Searched(String),
    TeaOpened(String),
    TeaClosed,
    TeaAdded(String),
    TeaTaken(String),
    TeaRemoved(String),
    EmptyPressed,
    CartEmptied,
    OrderPressed,
    OrderClosed,
    NameChanged(String),
    EmailChanged(String),
    AddressChanged(String),
    GiftChanged(bool),
    MessageChanged(String),
    OrderSent,
    OrdersPressed,
    QuestionClosed,
}

const STORAGE_KEY: &str = "shop";

impl App for TeaShop {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => return Storage::get(STORAGE_KEY).then_send(Event::Loaded),
            Event::WidthChanged(width) => model.width = width,
            Event::Loaded(result) => match load(result) {
                Ok(saved) => model.saved = Some(saved),
                Err(error) => {
                    model.problem = Some(format!("Could not read your cart: {error}"));
                }
            },
            Event::Saved(result) => {
                model.problem = result
                    .err()
                    .map(|error| format!("Could not save your cart: {error}"));
            }
            Event::TabSelected(tab) => model.tab = tab,
            Event::Searched(text) => model.search = text,
            Event::TeaOpened(id) => model.open = Some(id),
            Event::TeaClosed => model.open = None,
            Event::TeaAdded(id) => return change(model, |saved| saved.cart.add(&id)),
            Event::TeaTaken(id) => return change(model, |saved| saved.cart.take(&id)),
            Event::TeaRemoved(id) => return change(model, |saved| saved.cart.remove(&id)),
            Event::EmptyPressed => model.question = Some(Question::EmptyCart),
            Event::CartEmptied => {
                model.question = None;
                return change(model, |saved| saved.cart = shop::Cart::default());
            }
            Event::OrderPressed => model.form = Some(Form::default()),
            Event::OrderClosed => model.form = None,
            Event::NameChanged(name) => {
                return change(model, |saved| saved.customer.name = name);
            }
            Event::EmailChanged(email) => {
                return change(model, |saved| saved.customer.email = email);
            }
            Event::AddressChanged(address) => {
                return change(model, |saved| saved.customer.address = address);
            }
            Event::GiftChanged(is_gift) => {
                if let Some(form) = &mut model.form {
                    form.is_gift = is_gift;
                }
            }
            Event::MessageChanged(message) => {
                if let Some(form) = &mut model.form {
                    form.message = message;
                }
            }
            Event::OrderSent => return send(model),
            Event::OrdersPressed => {
                model.question = None;
                model.tab = ORDERS;
            }
            Event::QuestionClosed => model.question = None,
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        screens::all(model)
    }
}

fn load(result: DataResult) -> Result<Saved, String> {
    match result {
        Ok(Some(json)) => serde_json::from_slice(&json).map_err(|e| e.to_string()),
        Ok(None) => Ok(Saved::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// Changes what is kept on the device, and saves it.
fn change(model: &mut Model, change: impl FnOnce(&mut Saved)) -> Command<UiEffect, Event> {
    let Some(saved) = &mut model.saved else {
        return render();
    };
    change(saved);
    let json = serde_json::to_vec(saved).expect("it has only types that JSON supports");
    render().and(Storage::set(STORAGE_KEY, json).then_send(Event::Saved))
}

fn send(model: &mut Model) -> Command<UiEffect, Event> {
    let (Some(form), Some(saved)) = (&mut model.form, &model.saved) else {
        return Command::done();
    };
    if saved.customer.problems() != Problems::default() || saved.cart.is_empty() {
        form.is_checked = true;
        return render();
    }
    let gift = form.is_gift.then(|| form.message.trim().to_owned());
    model.form = None;
    let mut number = 0;
    let command = change(model, |saved| number = saved.order(gift).number);
    model.question = Some(Question::Ordered(number));
    command
}

#[cfg(test)]
mod tests {
    use everyrust_ui::storage::KeyValueOperation;

    use super::*;

    fn shop(events: impl IntoIterator<Item = Event>) -> Model {
        let mut model = Model::default();
        for event in [Event::Loaded(Ok(None))].into_iter().chain(events) {
            let _ = TeaShop.update(event, &mut model);
        }
        model
    }

    fn add(id: &str) -> Event {
        Event::TeaAdded(id.into())
    }

    #[test]
    fn the_cart_counts_and_is_saved() {
        let mut model = shop([add("black"), add("mint")]);

        let mut command = TeaShop.update(add("black"), &mut model);

        let cart = &model.saved.as_ref().unwrap().cart;
        assert_eq!((cart.count(), cart.total()), (3, 2 * 850 + 600));
        let save = command.effects().find_map(UiEffect::into_storage);
        let KeyValueOperation::Set { value, .. } = save.unwrap().operation else {
            panic!("the cart is not saved");
        };
        let read = load(Ok(Some(value))).unwrap();
        assert_eq!(&read.cart, cart);
    }

    #[test]
    fn one_pack_stays_until_the_tea_is_removed() {
        let take = || Event::TeaTaken("mint".into());
        let mut model = shop([add("mint"), add("mint"), take(), take(), take()]);
        assert_eq!(model.saved.as_ref().unwrap().cart.count(), 1);

        let _ = TeaShop.update(Event::TeaRemoved("mint".into()), &mut model);
        assert!(model.saved.unwrap().cart.is_empty());
    }

    #[test]
    fn an_order_needs_to_know_who_gets_it() {
        let mut model = shop([
            add("butter"),
            add("butter"),
            Event::OrderPressed,
            Event::NameChanged("Tashi".into()),
            Event::EmailChanged("tashi@".into()),
            Event::AddressChanged("  ".into()),
            Event::GiftChanged(true),
            Event::MessageChanged("Enjoy!".into()),
            Event::OrderSent,
        ]);
        assert!(model.form.as_ref().is_some_and(|form| form.is_checked));
        let saved = model.saved.as_ref().unwrap();
        assert!(saved.orders.is_empty());
        let problems = saved.customer.problems();
        assert_eq!(problems.name, None);
        assert_eq!(problems.email, Some("Write it like name@example.com"));
        assert_eq!(problems.address, Some("Write where the tea should go"));

        for event in [
            Event::EmailChanged("tashi@example.com ".into()),
            Event::AddressChanged("Paro".into()),
            Event::OrderSent,
        ] {
            let _ = TeaShop.update(event, &mut model);
        }

        assert!(model.form.is_none());
        assert!(matches!(model.question, Some(Question::Ordered(1))));
        let saved = model.saved.unwrap();
        assert!(saved.cart.is_empty());
        assert_eq!(saved.orders[0].packs, ["2 × Butter tea"]);
        assert_eq!(saved.orders[0].cents, 1980);
        assert_eq!(saved.orders[0].gift.as_deref(), Some("Enjoy!"));
    }

    #[test]
    fn data_that_can_not_be_read_is_never_replaced() {
        let mut model = Model::default();
        let _ = TeaShop.update(Event::Loaded(Ok(Some(b"damaged".to_vec()))), &mut model);
        assert!(model.problem.is_some());

        let mut command = TeaShop.update(add("mint"), &mut model);
        assert!(command.effects().find_map(UiEffect::into_storage).is_none());
    }

    #[test]
    fn a_tea_that_the_shop_does_not_sell_any_more_is_not_in_the_cart() {
        let json = br#"{"cart":{"lines":[{"tea":"gone","count":2},{"tea":"mint","count":1}]},
            "customer":{"name":"","address":""},"orders":[]}"#;
        let cart = load(Ok(Some(json.to_vec()))).unwrap().cart;
        assert_eq!((cart.count(), cart.total()), (1, 600));
    }

    #[test]
    fn search_looks_at_names_and_origins() {
        let ids = |text| shop::search(text).map(|tea| tea.id).collect::<Vec<_>>();
        assert_eq!(ids(" BHUTAN "), ["butter"]);
        assert_eq!(ids("mint"), ["mint"]);
        assert_eq!(ids("").len(), shop::TEAS.len());
    }
}
