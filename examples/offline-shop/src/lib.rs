//! A shop that works without a connection. Everything is in a database on the device, and the
//! server gets the bills when it can be reached.

use everyrust_core::{App, Command, render::render};
use everyrust_sync::{Report, Sender, Stopped};
use everyrust_ui::{DatabaseError, prelude::*};

mod data;

pub use data::{Bill, Product, Totals};

everyrust_ui::export_app!(
    Shop,
    start = Event::Started,
    phase = Event::PhaseChanged,
    online = Event::OnlineChanged,
);

#[derive(Default)]
pub struct Shop;

#[derive(Default)]
pub struct Model {
    tab: usize,
    search: String,
    products: Vec<Product>,
    pub bills: Vec<Bill>,
    totals: Totals,
    sender: Sender,
    /// Why the last bills could not be sent.
    stopped: Option<Stopped>,
    problem: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub enum Event {
    Started,
    PhaseChanged(Phase),
    OnlineChanged(bool),
    TabSelected(usize),
    SearchChanged(String),
    SellPressed(i64),
    ProblemClosed,
    SendPressed,
    RetryPressed(String),
    UndoPressed(String),
    Synced(Report),
    Found(Result<Vec<Product>, DatabaseError>),
    /// A bill was written, or one that the server refused was changed.
    Sold(Result<Vec<u64>, DatabaseError>),
    BillsLoaded(Result<Vec<Bill>, DatabaseError>),
    TotalsLoaded(Result<Option<Totals>, DatabaseError>),
}

impl App for Shop {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started | Event::Sold(Ok(_)) => return load(model).and(send(model)),
            Event::PhaseChanged(Phase::Foreground)
            | Event::OnlineChanged(true)
            | Event::SendPressed => return send(model),
            Event::PhaseChanged(Phase::Background) => {}
            Event::OnlineChanged(false) => model.stopped = Some(Stopped::Offline),
            Event::Synced(report) => {
                model.stopped = report.stopped;
                return load(model);
            }
            Event::RetryPressed(job) => return data::retry(&job, Event::Sold),
            Event::UndoPressed(job) => return data::undo(&job, Event::Sold),
            Event::TabSelected(tab) => model.tab = tab,
            Event::SearchChanged(text) => {
                model.search = text;
                return data::search(&model.search, Event::Found).and(render());
            }
            Event::SellPressed(product) => return data::sell(product, Event::Sold),
            Event::ProblemClosed => model.problem = None,
            Event::Found(Ok(products)) => model.products = products,
            Event::BillsLoaded(Ok(bills)) => model.bills = bills,
            Event::TotalsLoaded(Ok(totals)) => model.totals = totals.unwrap_or_default(),
            Event::Sold(Err(DatabaseError::Constraint(_))) => {
                model.problem = Some("There is none left");
            }
            Event::Found(Err(error))
            | Event::Sold(Err(error))
            | Event::BillsLoaded(Err(error))
            | Event::TotalsLoaded(Err(error)) => {
                model.problem = Some(match error {
                    DatabaseError::Unavailable => "A browser can't keep the shop",
                    _ => "The shop can't be read or saved",
                });
            }
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        let sell = with_problem(sell_screen(model), model.problem);
        Tabs::new(model.tab, Event::TabSelected)
            .tab("Sell", IconName::Cart, sell)
            .tab("Bills", IconName::List, bills_screen(model))
            .badge(model.totals.waiting)
            .into()
    }
}

fn load(model: &Model) -> Command<UiEffect, Event> {
    Command::all([
        data::search(&model.search, Event::Found),
        data::bills(Event::BillsLoaded),
        data::totals(Event::TotalsLoaded),
    ])
}

fn send(model: &Model) -> Command<UiEffect, Event> {
    data::send(&model.sender, Event::Synced)
}

fn sell_screen(model: &Model) -> Screen<Event> {
    let rows = List::new(
        &model.products,
        |product| product.id.to_string(),
        |product| {
            let stock = format!("{} · {} left", price(product.cents), product.stock);
            let texts = Column::new()
                .gap(Gap::Small)
                .child(Text::new(&product.name))
                .child(Text::new(stock).caption());
            Row::new()
                .child(texts.fill())
                .child(Button::new("Sell", Event::SellPressed(product.id)))
        },
    );
    let label = format!("Search {} products", model.totals.products);
    Screen::new("Shop", rows).search(label, &model.search, Event::SearchChanged)
}

fn bills_screen(model: &Model) -> Screen<Event> {
    let Totals {
        bills,
        waiting,
        cents,
        ..
    } = model.totals;
    let mut sum = Column::new()
        .gap(Gap::Small)
        .child(Text::new(price(cents)).title())
        .child(Text::new(format!("{bills} sold, {waiting} to send")).caption());
    if let Some(stopped) = model.stopped.as_ref().filter(|_| waiting > 0) {
        let reason = match stopped {
            Stopped::Offline => "The shop can't be reached. The bills are safe here.",
            _ => "The server has a problem. The bills are safe here.",
        };
        sum = sum
            .child(Text::new(reason).caption())
            .child(Button::new("Send now", Event::SendPressed));
    }
    let rows = List::new(
        &model.bills,
        |bill| bill.number.to_string(),
        |bill| {
            let state = match (bill.receipt, &bill.error) {
                (Some(receipt), _) => format!("Receipt {receipt}"),
                (None, Some(error)) => format!("Refused: {error}"),
                (None, None) => "Waiting".into(),
            };
            let title = format!("#{} {}", bill.number, bill.name);
            let row = Column::new()
                .gap(Gap::Small)
                .child(Text::new(title))
                .child(Text::new(format!("{} · {state}", price(bill.cents))).caption());
            match &bill.job {
                Some(job) if bill.error.is_some() => row.child(
                    Row::new()
                        .child(Button::new("Try again", Event::RetryPressed(job.clone())))
                        .child(Button::new("Undo", Event::UndoPressed(job.clone()))),
                ),
                _ => row,
            }
        },
    );
    Screen::new("Bills", Column::new().child(sum).child(rows))
}

fn with_problem(screen: Screen<Event>, problem: Option<&str>) -> Screen<Event> {
    match problem {
        Some(problem) => screen.alert(Alert::new(problem, "OK", Event::ProblemClosed)),
        None => screen,
    }
}

fn price(cents: i64) -> String {
    format!("Nu. {}.{:02}", cents / 100, cents % 100)
}
