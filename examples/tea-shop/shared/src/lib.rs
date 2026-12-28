//! A tea shop: a list, a cart that is kept on the device, and orders.
//!
//! It is an example, so an order is only saved on the device. `shop.rs` has the rules,
//! `theme.rs` the look, `ui` the app's own widgets, and `screens` what it shows.

mod screens;
mod shop;
mod theme;
mod ui;

use everyrust_core::{App, Command, render::render};
use everyrust_device::{Device, Haptic, ReadDevice};
use everyrust_files::{PickFiles, PickedFile, SaveFile};
use everyrust_notifications::{AllowNotifications, Reminder};
use everyrust_photos::{Photo, PickPhotos, PickVideos, TakePhoto, VideoFile};
use everyrust_scan::{Code, Format, ScanCode};
use everyrust_share::{CopyText, OpenLink, OpenSettings, Share};
use everyrust_sound::{RecordSound, Recording, StopRecording};
use everyrust_ui::{Now, plugin::PluginError, prelude::*, storage::DataResult};
use everyrust_unlock::{Lock, ReadLock, Unlock};

use shop::{Filter, Kind, Line, Problems, Saved, Sort};

everyrust_ui::export_app!(
    TeaShop,
    start = Event::Started,
    width = Event::WidthChanged,
    phase = Event::PhaseChanged,
    link = Event::LinkOpened,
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
    filter: Filter,
    /// Whether the sheet with the filter is open.
    is_filtering: bool,
    /// Read from the clock when the order form opens.
    today: Option<Date>,
    /// The id of the tea that is open.
    open: Option<String>,
    /// Which text about it is open.
    section: Option<usize>,
    /// The order form, if it is open.
    form: Option<Form>,
    question: Option<Question>,
    /// `None` if it could not be read.
    device: Option<Device>,
    /// `None` if the device has no screen lock.
    lock: Option<Lock>,
    /// The user has unlocked the orders. It ends when the app goes to the background.
    is_unlocked: bool,
}

impl Model {
    /// The orders have names and addresses in them.
    fn are_orders_hidden(&self) -> bool {
        // Without a screen lock, nobody could ever open them again.
        let is_locked = self.saved.as_ref().is_some_and(|saved| saved.is_locked);
        is_locked && self.lock.is_some() && !self.is_unlocked
    }
}

pub struct Form {
    delivery: Option<Date>,
    /// Show a notification on the day of the delivery.
    is_reminded: bool,
    /// Why there can be no notification.
    reminder_problem: Option<PluginError>,
    is_gift: bool,
    message: String,
    /// For the card.
    photo: Option<Photo>,
    /// Why there is no new photo. It is in the form, because the sheet would hide a message.
    photo_problem: Option<PluginError>,
    /// Also for the card, which plays it when it is opened.
    video: Option<VideoFile>,
    video_problem: Option<PluginError>,
    /// A message that the user says, which the card plays too.
    voice: Option<Recording>,
    is_recording: bool,
    voice_problem: Option<PluginError>,
    /// Remember the name and address for the next order.
    is_kept: bool,
    /// Show what is missing, after the first try.
    is_checked: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            delivery: None,
            is_reminded: false,
            reminder_problem: None,
            is_gift: false,
            message: String::new(),
            photo: None,
            photo_problem: None,
            video: None,
            video_problem: None,
            voice: None,
            is_recording: false,
            voice_problem: None,
            is_kept: true,
            is_checked: false,
        }
    }
}

pub enum Question {
    Ordered(u32),
    NotSold,
    EmptyCart,
}

pub const TEAS: usize = 0;
pub const CART: usize = 1;
pub const ORDERS: usize = 2;

/// What can happen.
#[derive(Clone, Debug)]
pub enum Event {
    Started,
    DeviceRead(Result<Device, PluginError>),
    LockRead(Result<Lock, PluginError>),
    LockChanged(bool),
    /// Whether it was the user, who wanted to turn on the lock.
    LockTried(Result<bool, PluginError>),
    UnlockPressed,
    Unlocked(Result<bool, PluginError>),
    WidthChanged(Width),
    PhaseChanged(Phase),
    LinkOpened(Link),
    Loaded(DataResult),
    Saved(DataResult),
    TabSelected(usize),
    Searched(String),
    /// Indexes in [`Kind::ALL`].
    KindsChosen(Vec<usize>),
    /// An index in [`Sort::ALL`].
    SortChosen(usize),
    FilterPressed,
    FilterClosed,
    FilterCleared,
    /// Scan the QR code of a tea, which has its link.
    ScanPressed,
    Scanned(Result<Option<Code>, PluginError>),
    TeaOpened(String),
    TeaClosed,
    SectionChanged(Option<usize>),
    /// These have the id of the tea.
    SharePressed(String),
    RecipeCopied(String),
    MorePressed,
    /// With what the user sees if it worked.
    Done(Option<&'static str>, Result<(), PluginError>),
    TeaAdded(String),
    TeaCounted(String, u32),
    TeaRemoved(String),
    /// Has the place in the cart where it was.
    TeaRestored(usize, Line),
    EmptyPressed,
    CartEmptied,
    OrderPressed,
    OrderClosed,
    ClockRead(Now),
    DeliveryChosen(Date),
    ReminderChanged(bool),
    ReminderAllowed(Result<(), PluginError>),
    NameChanged(String),
    EmailChanged(String),
    AddressChanged(String),
    TownChanged(String),
    GiftChanged(bool),
    MessageChanged(String),
    MessagePasted(String),
    PhotoPressed,
    CameraPressed,
    SettingsPressed,
    PhotoPicked(Result<Vec<Photo>, PluginError>),
    PhotoRemoved,
    VideoPressed,
    VideoPicked(Result<Vec<VideoFile>, PluginError>),
    VideoRemoved,
    RecordPressed,
    RecordStarted(Result<(), PluginError>),
    StopPressed,
    RecordStopped(Result<Option<Recording>, PluginError>),
    VoiceRemoved,
    KeepChanged(bool),
    OrderSent,
    /// Has the number of the order.
    OrderRepeated(String),
    OrdersPressed,
    CopySaved,
    CopyOpened,
    CopyPicked(Result<Vec<PickedFile>, PluginError>),
    CopyRead(Result<Vec<u8>, PluginError>),
    QuestionClosed,
}

const STORAGE_KEY: &str = "shop";
const NO_ORDERS: &str = "This file has no orders of the shop";
/// More than anybody orders. A larger file is something else.
const LARGEST_COPY: u64 = 1_000_000;
const WEBSITE: &str = "https://github.com/everyrust/everyrust";
const ABOUT_TEA: &str = "https://en.wikipedia.org/wiki/Tea";

impl App for TeaShop {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => {
                return Storage::get(STORAGE_KEY)
                    .then_send(Event::Loaded)
                    .and(ReadLock {}.request().then_send(Event::LockRead))
                    .and(ReadDevice {}.request().then_send(Event::DeviceRead));
            }
            Event::DeviceRead(device) => model.device = device.ok(),
            Event::LockRead(lock) => model.lock = lock.ok(),
            // Try it first, so that the user knows that it works.
            Event::LockChanged(true) => {
                return Unlock::new("Lock your orders")
                    .request()
                    .then_send(Event::LockTried);
            }
            Event::LockChanged(false) => return change(model, |saved| saved.is_locked = false),
            Event::LockTried(Ok(is_user)) => {
                model.is_unlocked = is_user;
                return change(model, |saved| saved.is_locked = is_user);
            }
            Event::UnlockPressed => {
                return Unlock::new("Show your orders")
                    .request()
                    .then_send(Event::Unlocked);
            }
            Event::Unlocked(Ok(is_user)) => model.is_unlocked = is_user,
            Event::LockTried(Err(error)) | Event::Unlocked(Err(error)) => {
                let read = ReadLock {}.request().then_send(Event::LockRead);
                return read.and(Command::event(Event::Done(None, Err(error))));
            }
            Event::WidthChanged(width) => model.width = width,
            // Hides the orders in the list of open apps, too.
            Event::PhaseChanged(Phase::Background) => model.is_unlocked = false,
            // It can be another day now, another language, or another lock.
            Event::PhaseChanged(Phase::Foreground) => {
                return Clock::now()
                    .then_send(Event::ClockRead)
                    .and(ReadLock {}.request().then_send(Event::LockRead))
                    .and(ReadDevice {}.request().then_send(Event::DeviceRead));
            }
            Event::LinkOpened(link) => return open(model, &link),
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
            Event::Searched(text) => model.filter.text = text,
            Event::KindsChosen(kinds) => {
                let kinds = kinds.iter().filter_map(|index| Kind::ALL.get(*index));
                model.filter.kinds = kinds.copied().collect();
            }
            Event::SortChosen(index) => {
                model.filter.sort = Sort::ALL.get(index).copied().unwrap_or_default();
            }
            Event::FilterPressed => model.is_filtering = true,
            Event::FilterClosed => model.is_filtering = false,
            Event::FilterCleared => {
                // Keeps the text, which has its own field.
                model.filter.kinds.clear();
                model.filter.sort = Sort::default();
            }
            Event::ScanPressed => {
                return ScanCode::only([Format::Qr])
                    .request()
                    .then_send(Event::Scanned);
            }
            Event::Scanned(Ok(Some(code))) => match code.text().parse() {
                Ok(link) => return open(model, &link),
                Err(_) => return Message::new("This code is not for the shop").show(),
            },
            Event::Scanned(Ok(None)) => return Command::done(),
            Event::TeaOpened(id) => {
                model.open = Some(id);
                model.section = Some(0);
            }
            Event::SectionChanged(section) => model.section = section,
            Event::TeaClosed => model.open = None,
            Event::SharePressed(id) => {
                let Some(tea) = shop::tea(&id) else {
                    return Command::done();
                };
                return Share::text(format!("{}: {}", tea.name, tea.about))
                    .link(WEBSITE)
                    .request()
                    .then_send(|result| Event::Done(None, result));
            }
            Event::RecipeCopied(id) => {
                let Some(tea) = shop::tea(&id) else {
                    return Command::done();
                };
                return CopyText::new(tea.brewing)
                    .request()
                    .then_send(|result| Event::Done(Some("Recipe copied"), result));
            }
            Event::MorePressed => {
                return OpenLink::to(ABOUT_TEA)
                    .request()
                    .then_send(|result| Event::Done(None, result));
            }
            Event::Done(text, result) => {
                let text = match result {
                    Ok(()) => text.map(Into::into),
                    Err(PluginError::Unavailable) => Some("This is not possible here".into()),
                    Err(error) => Some(error.to_string()),
                };
                return text.map_or_else(Command::done, |text: String| Message::new(text).show());
            }
            Event::TeaAdded(id) => return change(model, |saved| saved.cart.add(&id, 1)),
            Event::TeaCounted(id, count) => {
                return change(model, |saved| saved.cart.set_count(&id, count));
            }
            Event::TeaRemoved(id) => {
                let mut removed = None;
                let command = change(model, |saved| removed = saved.cart.remove(&id));
                let (Some((index, line)), Some(tea)) = (removed, shop::tea(&id)) else {
                    return command;
                };
                let message = Message::new(format!("{} removed", tea.name))
                    .action("Undo", Event::TeaRestored(index, line));
                return command.and(message.show());
            }
            Event::TeaRestored(index, line) => {
                return change(model, |saved| saved.cart.restore(index, line));
            }
            Event::EmptyPressed => model.question = Some(Question::EmptyCart),
            Event::CartEmptied => {
                model.question = None;
                return change(model, |saved| saved.cart = shop::Cart::default());
            }
            Event::OrderPressed => {
                model.form = Some(Form::default());
                return render().and(Clock::now().then_send(Event::ClockRead));
            }
            Event::ClockRead(now) => model.today = Some(now.date),
            Event::DeliveryChosen(day) => {
                if let Some(form) = &mut model.form {
                    form.delivery = Some(day);
                }
            }
            Event::ReminderChanged(is_reminded) => {
                if let Some(form) = &mut model.form {
                    form.is_reminded = is_reminded;
                    form.reminder_problem = None;
                    if is_reminded {
                        let ask = AllowNotifications {}.request();
                        return render().and(ask.then_send(Event::ReminderAllowed));
                    }
                }
            }
            Event::ReminderAllowed(result) => {
                if let (Some(form), Err(problem)) = (&mut model.form, result) {
                    form.is_reminded = false;
                    form.reminder_problem = Some(problem);
                }
            }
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
            Event::MessagePasted(text) => {
                if let Some(form) = &mut model.form {
                    form.message.push_str(&text);
                }
            }
            Event::PhotoPressed => {
                return PickPhotos::one().request().then_send(Event::PhotoPicked);
            }
            Event::CameraPressed => {
                return TakePhoto::new()
                    .request()
                    .then_send(|result| Event::PhotoPicked(result.map(Vec::from_iter)));
            }
            Event::SettingsPressed => {
                return OpenSettings {}
                    .request()
                    .then_send(|result| Event::Done(None, result));
            }
            Event::PhotoPicked(result) => {
                if let Some(form) = &mut model.form {
                    form.photo_problem = result.as_ref().err().cloned();
                    // Without a new one, the photo from before stays.
                    if let Some(photo) = result.into_iter().flatten().next() {
                        form.photo = Some(photo);
                    }
                }
            }
            Event::PhotoRemoved => {
                if let Some(form) = &mut model.form {
                    form.photo = None;
                }
            }
            Event::VideoPressed => {
                return PickVideos::one().request().then_send(Event::VideoPicked);
            }
            Event::VideoPicked(result) => {
                if let Some(form) = &mut model.form {
                    form.video_problem = result.as_ref().err().cloned();
                    if let Some(video) = result.into_iter().flatten().next() {
                        form.video = Some(video);
                    }
                }
            }
            Event::VideoRemoved => {
                if let Some(form) = &mut model.form {
                    form.video = None;
                }
            }
            Event::RecordPressed => {
                return RecordSound::new().request().then_send(Event::RecordStarted);
            }
            Event::RecordStarted(result) => {
                if let Some(form) = &mut model.form {
                    form.is_recording = result.is_ok();
                    form.voice_problem = result.err();
                }
            }
            Event::StopPressed => {
                return StopRecording::new()
                    .request()
                    .then_send(Event::RecordStopped);
            }
            Event::RecordStopped(result) => {
                if let Some(form) = &mut model.form {
                    form.is_recording = false;
                    form.voice_problem = result.as_ref().err().cloned();
                    // Without a new one, the message from before stays.
                    if let Some(voice) = result.ok().flatten() {
                        form.voice = Some(voice);
                    }
                }
            }
            Event::VoiceRemoved => {
                if let Some(form) = &mut model.form {
                    form.voice = None;
                }
            }
            Event::TownChanged(town) => {
                return change(model, |saved| saved.customer.town = town);
            }
            Event::KeepChanged(is_kept) => {
                if let Some(form) = &mut model.form {
                    form.is_kept = is_kept;
                }
            }
            Event::OrderSent => return send(model),
            Event::OrderRepeated(number) => {
                let number = number.parse().unwrap_or_default();
                let mut is_sold = false;
                let command = change(model, |saved| is_sold = saved.repeat(number));
                if is_sold {
                    let added = Message::new("Added to your cart")
                        .action("View cart", Event::TabSelected(CART));
                    return command.and(added.show());
                }
                model.question = Some(Question::NotSold);
                return command;
            }
            Event::OrdersPressed => {
                model.question = None;
                model.tab = ORDERS;
            }
            Event::CopySaved => {
                let Some(saved) = &model.saved else {
                    return Command::done();
                };
                return SaveFile::new("tea-shop-orders.json", saved.copy())
                    .request()
                    .then_send(|result| match result {
                        Ok(true) => Event::Done(Some("Copy saved"), Ok(())),
                        result => Event::Done(None, result.map(drop)),
                    });
            }
            Event::CopyOpened => {
                return PickFiles::one()
                    .only(["application/json"])
                    .request()
                    .then_send(Event::CopyPicked);
            }
            Event::CopyPicked(Ok(files)) => {
                return match files.first() {
                    None => Command::done(),
                    Some(file) if file.size() > LARGEST_COPY => Message::new(NO_ORDERS).show(),
                    Some(file) => file.read().then_send(Event::CopyRead),
                };
            }
            Event::CopyRead(Ok(file)) => {
                let mut added = None;
                let command = change(model, |saved| added = saved.add_copy(&file));
                let text = match added {
                    None => NO_ORDERS.into(),
                    Some(0) => "You have these orders already".into(),
                    Some(1) => "1 order added".into(),
                    Some(count) => format!("{count} orders added"),
                };
                return command.and(Message::new(text).show());
            }
            Event::CopyPicked(Err(error))
            | Event::CopyRead(Err(error))
            | Event::Scanned(Err(error)) => {
                return Command::event(Event::Done(None, Err(error)));
            }
            Event::QuestionClosed => model.question = None,
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        screens::all(model)
    }
}

/// Goes to the screen of a link: `teas/<id>`, `cart` or `orders`.
fn open(model: &mut Model, link: &Link) -> Command<UiEffect, Event> {
    let (tab, tea) = match link.path()[..] {
        ["teas", id] if shop::tea(id).is_some() => (TEAS, Some(id.to_owned())),
        ["teas"] | [] => (TEAS, None),
        ["cart"] => (CART, None),
        ["orders"] => (ORDERS, None),
        _ => return Message::new("We don't have what this link is for").show(),
    };
    // Nothing may be above the screen.
    model.form = None;
    model.question = None;
    model.is_filtering = false;
    model.tab = tab;
    model.section = tea.as_ref().map(|_| 0);
    model.open = tea;
    render()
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
    let is_ready = saved.customer.problems() == Problems::default() && !saved.cart.is_empty();
    let (true, Some(delivery)) = (is_ready, form.delivery) else {
        form.is_checked = true;
        return render().and(Haptic::Error.play());
    };
    let gift = form.is_gift.then(|| form.message.trim().to_owned());
    let (is_kept, is_reminded) = (form.is_kept, form.is_reminded);
    model.form = None;
    let mut number = 0;
    let mut packs = String::new();
    let command = change(model, |saved| {
        let order = saved.order(gift, delivery);
        (number, packs) = (order.number, order.packs.join(", "));
        if !is_kept {
            saved.customer = shop::Customer::default();
        }
    });
    model.question = Some(Question::Ordered(number));
    let command = command.and(Haptic::Success.play());
    if !is_reminded {
        return command;
    }
    let reminder = Reminder::new(
        format!("order-{number}"),
        delivery,
        shop::MORNING,
        "Your tea comes today",
    );
    let reminder = reminder.text(packs).link("teashop://orders").request();
    command.and(reminder.then_send(|result| Event::Done(None, result)))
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

    fn haptic(event: Event, model: &mut Model) -> Option<Haptic> {
        let mut command = TeaShop.update(event, model);
        let request = command.effects().find_map(UiEffect::into_plugin)?;
        request.operation.read()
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
    fn a_tea_can_be_shared_and_its_recipe_copied() {
        let mint = shop::tea("mint").unwrap();
        let mut model = shop([]);
        let mut ask = |event| {
            let mut command = TeaShop.update(event, &mut model);
            let request = command.effects().find_map(UiEffect::into_plugin);
            request.unwrap().operation
        };
        let share = Share::text(format!("Garden mint: {}", mint.about)).link(WEBSITE);
        assert_eq!(ask(Event::SharePressed("mint".into())).read(), Some(share));
        let copy = CopyText::new(mint.brewing);
        assert_eq!(ask(Event::RecipeCopied("mint".into())).read(), Some(copy));

        let failed = Event::Done(None, Err(PluginError::Unavailable));
        let mut command = TeaShop.update(failed, &mut model);
        let message = command.effects().find_map(UiEffect::into_message);
        assert_eq!(message.unwrap().operation.text, "This is not possible here");
    }

    #[test]
    fn the_card_keeps_its_photo_until_another_one_is_picked() {
        let mut model = shop([Event::OrderPressed, Event::GiftChanged(true)]);
        let mut command = TeaShop.update(Event::PhotoPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(PickPhotos::one()));

        let photo = Photo::new("file:///photo.jpg", 4, 3);
        let _ = TeaShop.update(Event::PhotoPicked(Ok(vec![photo.clone()])), &mut model);
        let _ = TeaShop.update(Event::PhotoPicked(Ok(vec![])), &mut model);
        let _ = TeaShop.update(
            Event::PhotoPicked(Err(PluginError::Unavailable)),
            &mut model,
        );
        let form = model.form.as_ref().unwrap();
        assert_eq!(form.photo, Some(photo));
        assert!(form.photo_problem.is_some());
        let _ = TeaShop.update(Event::PhotoRemoved, &mut model);
        assert_eq!(model.form.unwrap().photo, None);
    }

    #[test]
    fn the_card_can_have_a_video() {
        let mut model = shop([Event::OrderPressed, Event::GiftChanged(true)]);
        let mut command = TeaShop.update(Event::VideoPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(PickVideos::one()));

        let length = std::time::Duration::from_secs(4);
        let video = VideoFile::new("file:///video.mov", 1080, 1920, length, 9_000_000);
        let _ = TeaShop.update(Event::VideoPicked(Ok(vec![video.clone()])), &mut model);
        let _ = TeaShop.update(Event::VideoPicked(Ok(vec![])), &mut model);
        assert_eq!(model.form.as_ref().unwrap().video, Some(video));
        let _ = TeaShop.update(Event::VideoRemoved, &mut model);
        assert_eq!(model.form.unwrap().video, None);
    }

    #[test]
    fn the_card_can_have_a_message_to_listen_to() {
        let mut model = shop([Event::OrderPressed, Event::GiftChanged(true)]);
        let mut command = TeaShop.update(Event::RecordPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(RecordSound::new()));
        let _ = TeaShop.update(Event::RecordStarted(Ok(())), &mut model);
        assert!(model.form.as_ref().unwrap().is_recording);

        let mut command = TeaShop.update(Event::StopPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(StopRecording::new()));
        let length = std::time::Duration::from_secs(5);
        let voice = Recording::new("file:///voice.m4a", length, 40_000, "audio/mp4");
        let _ = TeaShop.update(Event::RecordStopped(Ok(Some(voice.clone()))), &mut model);
        let form = model.form.as_ref().unwrap();
        assert_eq!(
            (form.voice.as_ref(), form.is_recording),
            (Some(&voice), false)
        );

        // The user didn't allow the microphone.
        let _ = TeaShop.update(Event::RecordStarted(Err(PluginError::Denied)), &mut model);
        let form = model.form.as_ref().unwrap();
        assert_eq!(form.voice_problem, Some(PluginError::Denied));
        assert_eq!(form.voice, Some(voice));
        let _ = TeaShop.update(Event::VoiceRemoved, &mut model);
        assert_eq!(model.form.unwrap().voice, None);
    }

    #[test]
    fn a_copy_of_the_orders_can_be_opened_on_another_device() {
        let day = Date::new(2026, 12, 28).unwrap();
        let order = |saved: &mut shop::Saved, tea: &str| {
            saved.cart.add(tea, 1);
            saved.order(None, day);
        };
        let mut old = shop([]);
        let saved = old.saved.as_mut().unwrap();
        order(saved, "mint");
        order(saved, "black");
        let mut command = TeaShop.update(Event::CopySaved, &mut old);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        let copy = old.saved.unwrap().copy();
        let file = SaveFile::new("tea-shop-orders.json", copy.clone());
        assert_eq!(request.operation.read(), Some(file));

        let mut model = shop([]);
        order(model.saved.as_mut().unwrap(), "white");
        let mut message = |event| {
            let mut command = TeaShop.update(event, &mut model);
            let message = command.effects().find_map(UiEffect::into_message);
            message.map(|message| message.operation.text)
        };
        assert_eq!(
            message(Event::CopyRead(Ok(copy))).as_deref(),
            Some("1 order added")
        );
        assert_eq!(
            message(Event::CopyRead(Ok(b"{}".to_vec()))).as_deref(),
            Some(NO_ORDERS)
        );
        let large = PickedFile::new("file:///1", "a.json", LARGEST_COPY + 1);
        assert_eq!(
            message(Event::CopyPicked(Ok(vec![large]))).as_deref(),
            Some(NO_ORDERS)
        );
        assert_eq!(message(Event::CopyPicked(Ok(vec![]))), None);
        let orders = model.saved.unwrap().orders;
        let packs: Vec<_> = orders.iter().map(|order| &order.packs[0][..]).collect();
        assert_eq!(packs, ["1 × Mountain black", "1 × Silver needle"]);
    }

    #[test]
    fn locked_orders_are_hidden_until_the_user_unlocks_them() {
        let mut model = shop([Event::LockRead(Ok(Lock::FaceId))]);
        let mut command = TeaShop.update(Event::LockChanged(true), &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert!(request.operation.read::<Unlock>().is_some());
        assert!(!model.saved.as_ref().unwrap().is_locked);

        let _ = TeaShop.update(Event::LockTried(Ok(true)), &mut model);
        assert!(!model.are_orders_hidden());
        let _ = TeaShop.update(Event::PhaseChanged(Phase::Background), &mut model);
        assert!(model.are_orders_hidden());
        let _ = TeaShop.update(Event::Unlocked(Ok(false)), &mut model);
        assert!(model.are_orders_hidden());
        let _ = TeaShop.update(Event::Unlocked(Ok(true)), &mut model);
        assert!(!model.are_orders_hidden());

        // The user turned off the screen lock of the device.
        let _ = TeaShop.update(Event::PhaseChanged(Phase::Background), &mut model);
        let _ = TeaShop.update(Event::LockRead(Err(PluginError::Unavailable)), &mut model);
        assert!(!model.are_orders_hidden());
    }

    #[test]
    fn the_qr_code_of_a_tea_opens_it() {
        let mut model = shop([Event::TabSelected(CART)]);
        let mut command = TeaShop.update(Event::ScanPressed, &mut model);
        let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(request.operation.read(), Some(ScanCode::only([Format::Qr])));

        let code = Code::new("teashop://teas/mint", Format::Qr);
        let _ = TeaShop.update(Event::Scanned(Ok(Some(code))), &mut model);
        assert_eq!((model.tab, model.open.as_deref()), (TEAS, Some("mint")));
        // Closed without a code.
        let _ = TeaShop.update(Event::Scanned(Ok(None)), &mut model);
        assert_eq!(model.open.as_deref(), Some("mint"));
    }

    #[test]
    fn a_link_opens_its_screen() {
        let link = |url: &str| Event::LinkOpened(url.parse().unwrap());
        let mut model = shop([Event::TabSelected(CART), Event::OrderPressed]);

        let _ = TeaShop.update(link("teashop://teas/mint"), &mut model);
        assert_eq!((model.tab, model.open.as_deref()), (TEAS, Some("mint")));
        assert!(model.form.is_none(), "the order form is above the tea");

        let _ = TeaShop.update(link("https://tea.example.com/cart"), &mut model);
        assert_eq!((model.tab, model.open.as_deref()), (CART, None));

        let mut command = TeaShop.update(link("teashop://teas/coffee"), &mut model);
        assert!(command.effects().any(|effect| effect.is_message()));
        assert_eq!(model.tab, CART, "it stays where it was");
    }

    #[test]
    fn one_pack_stays_until_the_tea_is_removed() {
        let count = |count| Event::TeaCounted("mint".into(), count);
        let mut model = shop([add("mint"), count(5)]);
        assert_eq!(model.saved.as_ref().unwrap().cart.count(), 5);
        let _ = TeaShop.update(count(0), &mut model);
        assert_eq!(model.saved.as_ref().unwrap().cart.count(), 1);

        let _ = TeaShop.update(Event::TeaRemoved("mint".into()), &mut model);
        assert!(model.saved.unwrap().cart.is_empty());
    }

    #[test]
    fn a_removed_tea_comes_back_to_its_place() {
        let mut model = shop([add("black"), add("mint"), add("mint"), add("butter")]);
        let before = model.saved.as_ref().unwrap().cart.clone();
        let remove = Event::TeaRemoved("mint".into());

        let mut command = TeaShop.update(remove.clone(), &mut model);
        let effects: Vec<_> = command.effects().collect();
        let message = effects.into_iter().find_map(UiEffect::into_message);
        let mut message = message.unwrap();
        assert_eq!(message.operation.text, "Garden mint removed");
        assert_eq!(model.saved.as_ref().unwrap().cart.count_of("mint"), 0);

        message.resolve(true).unwrap();
        let undo = command.events().next().unwrap();
        let _ = TeaShop.update(undo.clone(), &mut model);
        assert_eq!(model.saved.as_ref().unwrap().cart, before);

        // The packs that the user added in between stay too.
        for event in [remove, add("mint"), undo] {
            let _ = TeaShop.update(event, &mut model);
        }
        assert_eq!(model.saved.unwrap().cart.count_of("mint"), 3);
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
        assert_eq!(haptic(Event::OrderSent, &mut model), Some(Haptic::Error));
        let saved = model.saved.as_ref().unwrap();
        assert!(saved.orders.is_empty());
        let problems = saved.customer.problems();
        assert_eq!(problems.name, None);
        assert_eq!(problems.email, Some("Write it like name@example.com"));
        assert_eq!(problems.address, Some("Write where the tea should go"));
        assert_eq!(problems.town, Some("Write your town"));

        for event in [
            Event::EmailChanged("tashi@example.com ".into()),
            Event::AddressChanged("Main street 1".into()),
            Event::TownChanged("Paro".into()),
            Event::KeepChanged(false),
            Event::OrderSent,
        ] {
            let _ = TeaShop.update(event, &mut model);
        }
        // The day is still missing.
        assert!(model.form.is_some());
        let day = Date::new(2026, 12, 28).unwrap();
        let _ = TeaShop.update(Event::DeliveryChosen(day), &mut model);
        assert_eq!(haptic(Event::OrderSent, &mut model), Some(Haptic::Success));

        assert!(model.form.is_none());
        assert!(matches!(model.question, Some(Question::Ordered(1))));
        let saved = model.saved.unwrap();
        assert!(saved.cart.is_empty());
        assert_eq!(saved.orders[0].packs, ["2 × Butter tea"]);
        assert_eq!(saved.orders[0].cents, 1980);
        assert_eq!(saved.orders[0].gift.as_deref(), Some("Enjoy!"));
        assert_eq!(saved.orders[0].customer.town, "Paro");
        assert_eq!(saved.orders[0].delivery, Some(day));
        assert_eq!(saved.customer, shop::Customer::default());
    }

    #[test]
    fn an_order_can_have_a_reminder() {
        let customer =
            r#"{"name":"Tashi","email":"t@example.com","address":"Main street 1","town":"Paro"}"#;
        let saved = format!(r#"{{"cart":{{"lines":[]}},"customer":{customer},"orders":[]}}"#);
        let day = Date::new(2026, 12, 28).unwrap();
        let mut model = shop([
            Event::Loaded(Ok(Some(saved.into()))),
            add("mint"),
            Event::OrderPressed,
            Event::DeliveryChosen(day),
        ]);

        // The user is asked when they turn it on, and it goes back if they say no.
        let mut command = TeaShop.update(Event::ReminderChanged(true), &mut model);
        let ask = command.effects().find_map(UiEffect::into_plugin).unwrap();
        assert_eq!(ask.operation.read(), Some(AllowNotifications {}));
        let no = Event::ReminderAllowed(Err(PluginError::Denied));
        let _ = TeaShop.update(no, &mut model);
        assert!(!model.form.as_ref().unwrap().is_reminded);

        let _ = TeaShop.update(Event::ReminderChanged(true), &mut model);
        let _ = TeaShop.update(Event::ReminderAllowed(Ok(())), &mut model);
        let mut command = TeaShop.update(Event::OrderSent, &mut model);
        let reminder = command
            .effects()
            .filter_map(UiEffect::into_plugin)
            .find_map(|request| request.operation.read::<Reminder>());
        let title = "Your tea comes today";
        let expected = Reminder::new("order-1", day, shop::MORNING, title)
            .text("1 × Garden mint")
            .link("teashop://orders");
        assert_eq!(reminder, Some(expected));
    }

    #[test]
    fn a_delivery_is_from_tomorrow_to_a_month_later() {
        let mut model = shop([add("mint")]);
        let mut command = TeaShop.update(Event::OrderPressed, &mut model);
        assert!(command.effects().any(|e| matches!(e, UiEffect::Clock(_))));

        let date = Date::new(2026, 12, 24).unwrap();
        let time = Time::new(18, 0).unwrap();
        let _ = TeaShop.update(Event::ClockRead(Now { date, time }), &mut model);
        let days = shop::delivery_days(model.today.unwrap());
        assert_eq!(days.start().to_string(), "2026-12-25");
        assert_eq!(days.end().to_string(), "2027-01-23");
    }

    #[test]
    fn an_order_can_be_repeated_if_the_shop_still_sells_the_teas() {
        // The first order is from before the shop kept its teas.
        let json = br#"{"cart":{"lines":[{"tea":"mint","count":19}]},
            "customer":{"name":"","address":""},"orders":[
            {"number":2,"customer":{"name":"","address":""},"gift":null,"packs":[],"cents":0,
             "lines":[{"tea":"gone","count":1},{"tea":"mint","count":3},{"tea":"black","count":2}]},
            {"number":1,"customer":{"name":"","address":""},"gift":null,"packs":[],"cents":0}]}"#;
        let mut model = Model::default();
        let _ = TeaShop.update(Event::Loaded(Ok(Some(json.to_vec()))), &mut model);

        let _ = TeaShop.update(Event::OrderRepeated("1".into()), &mut model);
        assert!(matches!(model.question, Some(Question::NotSold)));
        assert_eq!(model.tab, 0);

        let mut command = TeaShop.update(Event::OrderRepeated("2".into()), &mut model);
        let message = command.effects().find_map(UiEffect::into_message).unwrap();
        assert_eq!(message.operation.text, "Added to your cart");
        let cart = &model.saved.as_ref().unwrap().cart;
        assert_eq!(
            (cart.count_of("mint"), cart.count_of("black")),
            (shop::MOST, 2)
        );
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
    fn the_filter_uses_text_kinds_and_order() {
        let ids = |text: &str, kinds: &[usize], sort| {
            let events = [
                Event::Searched(text.into()),
                Event::KindsChosen(kinds.to_vec()),
                Event::SortChosen(sort),
            ];
            let teas = shop(events).filter.teas();
            teas.iter().map(|tea| tea.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(" BHUTAN ", &[], 0), ["butter"]);
        assert_eq!(ids("mint", &[], 0), ["mint"]);
        assert_eq!(ids("", &[], 0).len(), shop::TEAS.len());
        assert_eq!(ids("", &[0, 3], 1), ["mint", "hibiscus", "black", "butter"]);
        assert_eq!(ids("", &[1, 2], 2), ["white", "green"]);
        assert!(ids("mint", &[0], 0).is_empty());

        let mut model = shop([
            Event::Searched("a".into()),
            Event::KindsChosen(vec![0, 3]),
            Event::SortChosen(1),
        ]);
        let summary = model.filter.summary();
        assert_eq!(
            summary.as_deref(),
            Some("Black, Herbal · Sorted by lowest price")
        );
        let _ = TeaShop.update(Event::FilterCleared, &mut model);
        assert_eq!(model.filter.summary(), None);
        assert_eq!(model.filter.text, "a");
    }
}
