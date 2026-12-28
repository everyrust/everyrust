//! A notes app with all of its UI in Rust.

use std::ops::RangeInclusive;

use everyrust_core::{App, Command, render::render};
use everyrust_ui::{
    Now,
    http::{self, Response},
    prelude::*,
    storage::DataResult,
};
use serde::{Deserialize, Serialize};

everyrust_ui::export_app!(Notes, start = Event::Started, width = Event::WidthChanged);

#[derive(Default)]
pub struct Notes;

#[derive(Clone, Debug)]
pub enum Event {
    Started,
    WidthChanged(Width),
    Loaded(DataResult),
    Saved(DataResult),
    TabSelected(usize),
    AddPressed,
    NoteOpened(u32),
    WentBack,
    TitleChanged(String),
    BodyChanged(String),
    NoteDeleted(String),
    NoteStarred(String),
    IdeaPressed(u32),
    IdeaReceived(u32, http::Result<Response<String>>),
    FilterChanged(String),
    ShufflePressed,
    InternetToggled(bool),
    SeasonChosen(usize),
    AgreeChanged(bool),
    GuestsChanged(i32),
    ClockRead(Now),
    DayChosen(Date),
    TripChosen(RangeInclusive<Date>),
    TimeChosen(Time),
    ColorsChosen(Vec<usize>),
    TownChanged(String),
    TownChosen(usize),
    GreetPressed,
    NameChanged(String),
    GreetClosed,
    GreetingSent,
    ResetPressed,
    ResetConfirmed,
    ResetUndone,
    AlertClosed,
    SectionChanged(Option<usize>),
}

#[derive(Serialize, Deserialize)]
pub struct Note {
    id: u32,
    title: String,
    body: String,
    /// Older notes don't have it.
    #[serde(default)]
    is_starred: bool,
}

/// What is kept on the device.
#[derive(Serialize, Deserialize)]
struct Saved {
    notes: Vec<Note>,
    next_id: u32,
}

#[derive(Default)]
pub struct Model {
    width: Width,
    tab: usize,
    /// `None` until the notes are loaded. They can't be changed before that, so a
    /// save never replaces notes that were not read.
    saved: Option<Saved>,
    storage_problem: Option<String>,
    open: Option<u32>,
    idea: Idea,
    filter: String,
    /// How often the pictures were shuffled.
    shuffles: u32,
    demo: Demo,
    demo_before_reset: Demo,
    /// When the app started.
    now: Option<Now>,
}

/// The "Widgets" tab. It is not kept on the device.
#[derive(Default)]
struct Demo {
    internet: bool,
    season: Option<usize>,
    agrees: bool,
    guests: i32,
    day: Option<Date>,
    trip: Option<RangeInclusive<Date>>,
    time: Option<Time>,
    colors: Vec<usize>,
    town: String,
    section: Option<usize>,
    name: String,
    is_greeting: bool,
    alert: Option<DemoAlert>,
}

enum DemoAlert {
    Hello,
    Reset,
}

/// The request for an idea, for the open note.
#[derive(Default)]
enum Idea {
    #[default]
    None,
    Loading,
    Failed(String),
}

/// The notes on the first launch.
impl Default for Saved {
    fn default() -> Self {
        let note = |id, title: &str, body: &str| Note {
            id,
            title: title.into(),
            body: body.into(),
            is_starred: false,
        };
        Self {
            notes: vec![
                note(1, "Welcome", "This whole screen is written in Rust."),
                note(2, "Shopping", "Milk, eggs, bread"),
            ],
            next_id: 3,
        }
    }
}

impl Model {
    fn note(&mut self, id: u32) -> Option<&mut Note> {
        let notes = &mut self.saved.as_mut()?.notes;
        notes.iter_mut().find(|note| note.id == id)
    }

    fn open_note(&mut self) -> Option<&mut Note> {
        self.note(self.open?)
    }

    fn open(&mut self, id: Option<u32>) {
        self.open = id;
        self.idea = Idea::None;
    }
}

const STORAGE_KEY: &str = "notes";

fn save(model: &Model) -> Command<UiEffect, Event> {
    let Some(saved) = &model.saved else {
        return render();
    };
    let json = serde_json::to_vec(saved).expect("notes have only types that JSON supports");
    render().and(Storage::set(STORAGE_KEY, json).then_send(Event::Saved))
}

fn load(result: DataResult) -> Result<Saved, String> {
    match result {
        Ok(Some(json)) => serde_json::from_slice(&json).map_err(|e| e.to_string()),
        Ok(None) => Ok(Saved::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// Answers with a short sentence.
const IDEA_URL: &str = "https://api.github.com/zen";

/// How many rows the "10,000 rows" tab has, to try the framework with a long list.
const ROWS: u32 = 10_000;

/// How many rows the "Pictures" tab has, to try the framework with much to draw.
const PICTURES: u32 = 200;

impl App for Notes {
    type Event = Event;
    type Model = Model;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
        match event {
            Event::Started => {
                return Storage::get(STORAGE_KEY)
                    .then_send(Event::Loaded)
                    .and(Clock::now().then_send(Event::ClockRead));
            }
            Event::ClockRead(now) => model.now = Some(now),
            Event::WidthChanged(width) => model.width = width,
            Event::Loaded(result) => match load(result) {
                Ok(saved) => model.saved = Some(saved),
                Err(error) => {
                    model.storage_problem = Some(format!("Could not read your notes: {error}"));
                }
            },
            Event::Saved(result) => {
                model.storage_problem = result
                    .err()
                    .map(|error| format!("Could not save your notes: {error}"));
            }
            Event::TabSelected(tab) => model.tab = tab,
            Event::AddPressed => {
                let Some(saved) = &mut model.saved else {
                    return Command::done();
                };
                let id = saved.next_id;
                saved.next_id += 1;
                saved.notes.insert(
                    0,
                    Note {
                        id,
                        title: String::new(),
                        body: String::new(),
                        is_starred: false,
                    },
                );
                model.open(Some(id));
                return save(model);
            }
            Event::NoteOpened(id) => model.open(Some(id)),
            Event::WentBack => model.open(None),
            Event::TitleChanged(title) => {
                if let Some(note) = model.open_note() {
                    note.title = title;
                }
                return save(model);
            }
            Event::BodyChanged(body) => {
                if let Some(note) = model.open_note() {
                    note.body = body;
                }
                return save(model);
            }
            Event::NoteDeleted(id) => {
                if let Some(saved) = &mut model.saved {
                    saved.notes.retain(|note| note.id.to_string() != id);
                }
                return save(model);
            }
            Event::NoteStarred(id) => {
                if let Some(note) = id.parse().ok().and_then(|id| model.note(id)) {
                    note.is_starred = !note.is_starred;
                }
                return save(model);
            }
            Event::IdeaPressed(id) => {
                if matches!(model.idea, Idea::Loading) {
                    return Command::done();
                }
                model.idea = Idea::Loading;
                return render().and(
                    Http::get(IDEA_URL)
                        .expect_string()
                        .build()
                        .then_send(move |result| Event::IdeaReceived(id, result)),
                );
            }
            Event::IdeaReceived(id, result) => {
                let is_open = model.open == Some(id);
                match result.and_then(|mut response| {
                    response
                        .take_body()
                        .ok_or(http::HttpError::BodyAlreadyTaken)
                }) {
                    Ok(idea) => {
                        // The note may be closed or deleted by now.
                        if let Some(note) = model.note(id) {
                            if !note.body.is_empty() {
                                note.body.push('\n');
                            }
                            note.body.push_str(idea.trim());
                        }
                        if is_open {
                            model.idea = Idea::None;
                        }
                        return save(model);
                    }
                    Err(error) if is_open => model.idea = Idea::Failed(error.to_string()),
                    Err(_) => {}
                }
            }
            Event::FilterChanged(filter) => model.filter = filter,
            Event::ShufflePressed => model.shuffles += 1,
            Event::InternetToggled(on) => model.demo.internet = on,
            Event::SeasonChosen(season) => model.demo.season = Some(season),
            Event::AgreeChanged(agrees) => model.demo.agrees = agrees,
            Event::GuestsChanged(guests) => model.demo.guests = guests,
            Event::DayChosen(day) => model.demo.day = Some(day),
            Event::TripChosen(days) => model.demo.trip = Some(days),
            Event::TimeChosen(time) => model.demo.time = Some(time),
            Event::ColorsChosen(colors) => model.demo.colors = colors,
            Event::TownChanged(town) => model.demo.town = town,
            Event::TownChosen(index) => {
                if let Some(town) = towns(&model.demo.town).nth(index) {
                    model.demo.town = town.into();
                }
            }
            Event::GreetPressed => model.demo.is_greeting = true,
            Event::NameChanged(name) => model.demo.name = name,
            Event::GreetClosed => model.demo.is_greeting = false,
            Event::GreetingSent => {
                model.demo.is_greeting = false;
                model.demo.alert = Some(DemoAlert::Hello);
            }
            Event::ResetPressed => model.demo.alert = Some(DemoAlert::Reset),
            Event::ResetConfirmed => {
                model.demo.alert = None;
                model.demo_before_reset = std::mem::take(&mut model.demo);
                return render().and(
                    Message::new("The tab is reset")
                        .action("Undo", Event::ResetUndone)
                        .show(),
                );
            }
            Event::ResetUndone => model.demo = std::mem::take(&mut model.demo_before_reset),
            Event::AlertClosed => model.demo.alert = None,
            Event::SectionChanged(open) => model.demo.section = open,
        }
        render()
    }

    fn view(&self, model: &Model) -> Node<Event> {
        Tabs::new(model.tab, Event::TabSelected)
            .tab("Notes", IconName::Note, notes(model))
            .tab("10,000 rows", IconName::List, long_list(model))
            .tab(
                "Widgets",
                IconName::Settings,
                widgets(&model.demo, model.now, model.width),
            )
            .tab("Pictures", IconName::Star, pictures(model.shuffles))
            .into()
    }
}

fn notes(model: &Model) -> Navigation<Event> {
    let notes = model.saved.as_ref().map_or(&[][..], |saved| &saved.notes);
    let mut content = Column::new();
    if let Some(problem) = &model.storage_problem {
        content = content.child(Text::new(problem).caption());
    }
    let list = List::new(notes, |note| note.id.to_string(), row)
        .on_delete(Event::NoteDeleted)
        .action("Star", IconName::Star, Event::NoteStarred);
    let open = notes.iter().find(|note| Some(note.id) == model.open);
    let content = if model.width.is_wide() {
        // The list and the note next to each other.
        let note = match open {
            Some(note) => editor(note, &model.idea),
            None => {
                let hint = if notes.is_empty() {
                    ""
                } else {
                    "Choose a note"
                };
                Column::new()
                    .align(Align::Center)
                    .child(Text::new(hint).caption())
            }
        };
        let key = open.map_or_else(String::new, |note| note.id.to_string());
        content.child(Row::new().gap(Gap::Large).child(list).child(note.key(key)))
    } else {
        content.child(list)
    };
    let mut root = Screen::new("Notes", content);
    if model.saved.is_some() {
        root = root.toolbar(
            Button::new("Add note", Event::AddPressed)
                .icon(IconName::Add)
                .primary(),
        );
    }
    let navigation = Navigation::new(root, |_| Event::WentBack);

    match open {
        Some(note) if !model.width.is_wide() => navigation.push(
            note.id.to_string(),
            Screen::new(title(note), editor(note, &model.idea)),
        ),
        _ => navigation,
    }
}

fn title(note: &Note) -> &str {
    if note.title.is_empty() {
        "New note"
    } else {
        &note.title
    }
}

fn row(note: &Note) -> Button<Event> {
    let mut content = Column::new().child(Text::new(title(note)).headline());
    if !note.body.is_empty() {
        content = content.child(Text::new(&note.body).caption());
    }
    let button = Button::new(title(note), Event::NoteOpened(note.id));
    if note.is_starred {
        let star = Icon::new(IconName::Star, "Starred");
        button.content(Row::new().child(content.fill()).child(star))
    } else {
        button.content(content)
    }
}

fn editor(note: &Note, idea: &Idea) -> Column<Event> {
    let words = note.body.split_whitespace().count();
    let status = match idea {
        Idea::Failed(error) => format!("No idea this time: {error}"),
        Idea::Loading | Idea::None => format!("{words} words"),
    };
    let idea = match idea {
        Idea::Loading => "Getting an idea…",
        Idea::None | Idea::Failed(_) => "Get an idea",
    };
    Column::new()
        .child(TextField::new("Title", &note.title, Event::TitleChanged))
        .child(TextField::new("Write something", &note.body, Event::BodyChanged).multiline())
        .child(Text::new(status).caption())
        .child(Button::new(idea, Event::IdeaPressed(note.id)))
        .child(Button::new("Done", Event::WentBack).primary())
}

fn long_list(model: &Model) -> Navigation<Event> {
    let rows = (1..=ROWS)
        .map(|n| n.to_string())
        .filter(|n| n.contains(&model.filter));
    Navigation::new(
        Screen::new(
            "10,000 rows",
            List::new(rows, Clone::clone, |n| Text::new(format!("Row {n}"))),
        )
        .search("Number", &model.filter, Event::FilterChanged),
        |_| Event::WentBack,
    )
}

/// Rows with two photos each. The platform loads those that are on the screen, and moves the
/// rows to their new places after a shuffle.
fn pictures(shuffles: u32) -> Screen<Event> {
    let mut order: Vec<u32> = (1..=PICTURES).collect();
    if shuffles > 0 {
        // Spreads the numbers well enough to look random, and is the same in each test.
        order.sort_by_key(|n| (n + shuffles * PICTURES).wrapping_mul(2_654_435_761));
    }
    let photo = |n: u32, width, height| {
        Image::new(
            format!("https://picsum.photos/seed/{n}/{width}/{height}"),
            "",
        )
    };
    let rows = List::new(order, ToString::to_string, |n| {
        let title = Column::new()
            .gap(Gap::Small)
            .child(Text::new(format!("Picture {n}")).headline())
            .child(Text::new("From picsum.photos").caption());
        Column::new().child(photo(n, 960, 540).ratio(16, 9)).child(
            Row::new()
                .child(photo(n + PICTURES, 144, 144).small())
                .child(title.fill()),
        )
    });
    Screen::new("Pictures", rows).toolbar(Button::new("Shuffle", Event::ShufflePressed))
}

/// Loaded only when the user asks for it.
const INTERNET_IMAGE: &str = "https://avatars.githubusercontent.com/u/9919?s=200";
/// Free for every use (CC0).
const INTERNET_VIDEO: &str =
    "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4";

const SEASONS: [(&str, &str); 4] = [
    ("Spring", "Everything starts to grow"),
    ("Summer", "Long days"),
    ("Autumn", "Leaves fall, and the air is clear after the rain"),
    ("Winter", "Snow"),
];

const COLORS: [&str; 5] = ["Red", "Orange", "Yellow", "Green", "Blue"];

const TOWNS: [&str; 8] = [
    "Bumthang",
    "Gelephu",
    "Paro",
    "Phuentsholing",
    "Punakha",
    "Thimphu",
    "Trashigang",
    "Trongsa",
];

/// The towns that begin with the text, in any case.
fn towns(text: &str) -> impl Iterator<Item = &'static str> + use<> {
    let text = text.trim().to_lowercase();
    TOWNS
        .into_iter()
        .filter(move |town| !text.is_empty() && town.to_lowercase().starts_with(&text))
}

fn widgets(demo: &Demo, now: Option<Now>, width: Width) -> Screen<Event> {
    let mountains = include_bytes!("../assets/mountains.png");
    let mut content = Column::new()
        .child(Image::new(mountains, "Mountains at sunset").ratio(2, 1))
        .child(
            Row::new()
                .child(Image::new(mountains, "").small())
                .child(Text::new("The same image, small").fill()),
        )
        .child(Toggle::new(
            "Show media from the internet",
            demo.internet,
            Event::InternetToggled,
        ));
    if demo.internet {
        content = content
            .child(Image::new(INTERNET_IMAGE, "The GitHub logo").medium())
            .child(Video::new(INTERNET_VIDEO, "A flower opens"));
    }
    let cards = SEASONS
        .into_iter()
        .enumerate()
        .map(|(index, (name, text))| {
            let content = Column::new()
                .gap(Gap::Small)
                .child(Text::new(name).headline())
                .child(Text::new(text).caption());
            Card::new(content).on_press(name, Event::SeasonChosen(index))
        });
    let mut day = DatePicker::new("Day", demo.day, Event::DayChosen);
    let mut trip = DateRangePicker::new("Trip", demo.trip.clone(), Event::TripChosen);
    let mut started = Row::new();
    if let Some(now) = now {
        day = day.range(now.date..=now.date.add_days(60));
        trip = trip.range(now.date..=now.date.add_days(60));
        started = started
            .child(Text::new("Started:").caption())
            .child(Text::date(now.date).caption())
            .child(Text::time(now.time).caption());
    }
    let content = content
        .child(Grid::new(if width.is_wide() { 4 } else { 2 }).children(cards))
        .child(Select::new(
            "Season",
            SEASONS.map(|(name, _)| name),
            demo.season,
            Event::SeasonChosen,
        ))
        .child(Checkbox::new(
            "I like this season",
            demo.agrees,
            Event::AgreeChanged,
        ))
        .child(Animated::visible(
            demo.agrees,
            Transition::Scale,
            Text::new("So do we").caption(),
        ))
        .child(Stepper::new(
            "Guests",
            demo.guests,
            0..=12,
            Event::GuestsChanged,
        ))
        .child(Animated::changing(
            demo.guests.to_string(),
            Transition::Slide,
            Text::new(format!("Chairs for {}", demo.guests)).caption(),
        ))
        .child(day)
        .child(trip)
        .child(TimePicker::new("Time", demo.time, Event::TimeChosen))
        .child(started)
        .child(MultiSelect::new(
            "Colors",
            COLORS,
            demo.colors.iter().copied(),
            Event::ColorsChosen,
        ))
        .child(
            TextField::new("Town", &demo.town, Event::TownChanged)
                .suggestions(towns(&demo.town), Event::TownChosen),
        )
        .child(
            Accordion::new(demo.section, Event::SectionChanged)
                .section("What is this?", Text::new("Every widget of Everyrust."))
                .section("Is it native?", Text::new("Yes, on each platform.")),
        )
        .child(Button::new("Say hello", Event::GreetPressed).primary())
        .child(Button::new("Reset", Event::ResetPressed).destructive());

    let mut screen = Screen::new("Widgets", content);
    if demo.is_greeting {
        let is_too_long = demo.name.chars().count() > 20;
        let form = Column::new()
            .child(
                TextField::new("Your name", &demo.name, Event::NameChanged)
                    .kind(FieldKind::Name)
                    .error(is_too_long.then_some("Use 20 letters or fewer")),
            )
            .child(
                Button::new("Send", Event::GreetingSent)
                    .primary()
                    .disabled(demo.name.is_empty() || is_too_long),
            );
        screen = screen.sheet(Screen::new("Say hello", form), Event::GreetClosed);
    }
    match demo.alert {
        Some(DemoAlert::Hello) => screen.alert(Alert::new(
            format!("Hello, {}!", demo.name),
            "OK",
            Event::AlertClosed,
        )),
        Some(DemoAlert::Reset) => screen.alert(
            Alert::new("Reset this tab?", "Cancel", Event::AlertClosed)
                .message("Your notes stay as they are.")
                .action(Button::new("Reset", Event::ResetConfirmed).destructive()),
        ),
        None => screen,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use everyrust_ui::{
        Action, Patch, UiEvent, Widget,
        http::protocol::HttpResponse,
        storage::{KeyValueOperation, KeyValueResponse, KeyValueResult},
    };

    use super::*;

    /// The id of the first node that matches.
    fn find(nodes: &[Patch], matches: impl Fn(&Widget) -> bool + Copy) -> Option<u64> {
        fn search(
            node: &everyrust_ui::WireNode,
            matches: impl Fn(&Widget) -> bool + Copy,
        ) -> Option<u64> {
            if matches(&node.widget) {
                return Some(node.id);
            }
            node.children.iter().find_map(|c| search(c, matches))
        }
        nodes.iter().find_map(|patch| match patch {
            Patch::Root { node } | Patch::Insert { node, .. } => search(node, matches),
            _ => None,
        })
    }

    fn button(name: &'static str) -> impl Fn(&Widget) -> bool + Copy {
        move |w| matches!(w, Widget::Button { label, .. } if label == name)
    }

    /// Like a device: keeps what the app stores, and answers its requests.
    struct Device {
        ui: UiRuntime<Notes>,
        stored: Option<Vec<u8>>,
        idea: http::protocol::HttpResult,
        requests: Vec<String>,
    }

    impl Device {
        fn start(stored: Option<Vec<u8>>) -> (Self, Vec<Patch>) {
            let mut device = Self {
                ui: UiRuntime::default(),
                stored,
                idea: http::protocol::HttpResult::Err(http::HttpError::Timeout),
                requests: vec![],
            };
            let update = device.ui.send(Event::Started);
            device.run(update.effects);
            let patches = device.ui.start();
            (device, patches)
        }

        fn send(&mut self, node: u64, action: Action) -> Vec<Patch> {
            let update = self.ui.dispatch(UiEvent { node, action }).unwrap();
            let mut patches = update.patches;
            patches.extend(self.run(update.effects));
            patches
        }

        fn run(&mut self, mut effects: Vec<UiEffect>) -> Vec<Patch> {
            let mut patches = vec![];
            while let Some(effect) = effects.pop() {
                let update = match effect {
                    UiEffect::Render(_) => continue,
                    UiEffect::Clock(mut request) => {
                        let now = Now {
                            date: Date::new(2026, 12, 24).unwrap(),
                            time: Time::new(14, 30).unwrap(),
                        };
                        self.ui.resolve(&mut request, now)
                    }
                    UiEffect::Message(request) => panic!("{request:?}"),
                    UiEffect::SecureStorage(request) => panic!("{request:?}"),
                    UiEffect::Database(request) => panic!("{request:?}"),
                    UiEffect::Plugin(request) => panic!("{request:?}"),
                    UiEffect::Http(mut request) => {
                        self.requests.push(request.operation.url.clone());
                        self.ui.resolve(&mut request, self.idea.clone())
                    }
                    UiEffect::Storage(mut request) => {
                        let response = match request.operation.clone() {
                            KeyValueOperation::Get { .. } => KeyValueResponse::Get {
                                value: self.stored.clone().into(),
                            },
                            KeyValueOperation::Set { value, .. } => KeyValueResponse::Set {
                                previous: self.stored.replace(value).into(),
                            },
                            other => panic!("{other:?}"),
                        };
                        self.ui
                            .resolve(&mut request, KeyValueResult::Ok { response })
                    }
                }
                .unwrap();
                patches.extend(update.patches);
                effects.extend(update.effects);
            }
            patches
        }
    }

    fn shows(text: &'static str) -> impl Fn(&Widget) -> bool + Copy {
        move |w| matches!(w, Widget::Text { value, .. } if value.contains(text))
    }

    fn change(text: &str) -> Action {
        Action::Change { text: text.into() }
    }

    #[test]
    fn a_shuffle_moves_the_pictures_and_loses_none() {
        let (mut device, start) = Device::start(None);
        let shuffle = find(&start, button("Shuffle")).unwrap();
        let patches = device.send(shuffle, Action::Press);
        let moves = |p: &Patch| matches!(p, Patch::Move { .. });
        assert!(patches.iter().any(moves), "{patches:?}");
        assert!(patches.iter().all(moves), "{patches:?}");
    }

    #[test]
    fn add_type_and_go_back() {
        let (mut device, start) = Device::start(None);
        let add = find(&start, button("Add note")).unwrap();

        let editor = device.send(add, Action::Press);
        let field = find(&editor, |w| matches!(w, Widget::TextField { .. })).unwrap();
        let done = find(&editor, button("Done")).unwrap();

        // The field itself needs no patch, only the title and the row.
        let patches = device.send(field, change("Hi"));
        assert!(
            patches
                .iter()
                .all(|p| !matches!(p, Patch::Update { id, .. } if *id == field))
        );
        assert!(patches.len() <= 3, "{patches:?}");

        let patches = device.send(done, Action::Press);
        assert!(matches!(patches[..], [Patch::Remove { .. }]));

        // The next launch has the new note, and also the ones from before.
        let (_, start) = Device::start(device.stored);
        for text in ["Hi", "Welcome", "Shopping"] {
            assert!(find(&start, shows(text)).is_some(), "{text}");
        }
    }

    #[test]
    fn a_wide_window_shows_the_open_note_next_to_the_list() {
        let (mut device, start) = Device::start(None);
        let welcome = find(&start, button("Welcome")).unwrap();
        let editor = |w: &Widget| matches!(w, Widget::TextField { label, .. } if label == "Title");
        let screens = |patches: &[Patch]| find(patches, |w| matches!(w, Widget::Screen { .. }));

        let wide = device.ui.send(Event::WidthChanged(Width::Wide)).patches;
        let list = find(&wide, button("Welcome")).unwrap();
        assert_ne!(list, welcome);
        assert!(find(&wide, shows("Choose a note")).is_some());

        // The note doesn't get a screen of its own.
        let opened = device.send(list, Action::Press);
        assert!(find(&opened, editor).is_some());
        assert_eq!(screens(&opened), None);

        // It stays open, on its own screen, if there is less room.
        let narrow = device.ui.send(Event::WidthChanged(Width::Narrow)).patches;
        assert!(screens(&narrow).is_some());
        assert!(find(&narrow, editor).is_some());
    }

    #[test]
    fn an_idea_is_added_to_the_note_and_saved() {
        let (mut device, start) = Device::start(None);
        let welcome = find(&start, button("Welcome")).unwrap();
        let editor = device.send(welcome, Action::Press);
        let idea = find(&editor, button("Get an idea")).unwrap();

        // The first request fails, and the button can be used again.
        let patches = device.send(idea, Action::Press);
        assert!(patches.iter().any(|p| matches!(
            p,
            Patch::Update { widget: Widget::Text { value, .. }, .. } if value.contains("Timeout")
        )));

        let reply = HttpResponse::ok().body("Keep it simple.\n").build();
        device.idea = http::protocol::HttpResult::Ok(reply);
        device.send(idea, Action::Press);
        assert_eq!(device.requests, [IDEA_URL, IDEA_URL]);

        let saved: Saved = serde_json::from_slice(&device.stored.unwrap()).unwrap();
        assert_eq!(
            saved.notes[0].body,
            "This whole screen is written in Rust.\nKeep it simple."
        );
    }

    #[test]
    fn notes_that_can_not_be_read_are_not_replaced() {
        let damaged = Some(b"damaged".to_vec());
        let (device, start) = Device::start(damaged.clone());
        assert!(find(&start, shows("Could not read your notes")).is_some());
        assert!(find(&start, button("Add note")).is_none());
        assert_eq!(device.stored, damaged);
    }

    /// Run with `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints timings"]
    fn timings() {
        let mut ui = Device::start(None).0.ui;
        let time = |name,
                    ui: &mut UiRuntime<Notes>,
                    f: &mut dyn FnMut(&mut UiRuntime<Notes>) -> Vec<Patch>| {
            let start = Instant::now();
            let patches = f(ui);
            println!("{name}: {:?}, {} patches", start.elapsed(), patches.len());
            patches
        };
        let start = time("first screen", &mut ui, &mut UiRuntime::start);
        let filter = find(&start, |w| matches!(w, Widget::Search { .. })).unwrap();
        let add = find(&start, button("Add note")).unwrap();
        for (name, node, action) in [
            ("open a note", add, Action::Press),
            ("filter to 1", filter, Action::Change { text: "1".into() }),
            (
                "clear filter",
                filter,
                Action::Change {
                    text: String::new(),
                },
            ),
        ] {
            time(name, &mut ui, &mut |ui| {
                ui.dispatch(UiEvent {
                    node,
                    action: action.clone(),
                })
                .unwrap()
                .patches
            });
        }
    }
}
