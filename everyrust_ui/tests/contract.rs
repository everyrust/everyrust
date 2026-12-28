//! Holds the JSON that Rust writes to the fixtures that the Swift and Kotlin tests
//! read.
//!
//! If you change the protocol on purpose, run this with `UPDATE_FIXTURES=1`, and
//! then update the renderer until its tests pass.

use everyrust_core::{App, Command, render::render};
use everyrust_ui::{
    Action, DatabaseError, Host, Now, SecureStorageError, UiEvent,
    plugin::{self, Call, NativeView, PluginError},
    prelude::*,
    storage::{DataResult, ListResult, StatusResult},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default)]
struct Gallery;

#[derive(Default)]
struct Model {
    changed: bool,
}

#[derive(Clone)]
struct Change;

impl App for Gallery {
    type Event = Change;
    type Model = Model;
    type ViewModel = Node<Change>;
    type Effect = UiEffect;

    fn update(&self, _: Change, model: &mut Model) -> Command<UiEffect, Change> {
        model.changed = true;
        render()
    }

    /// Uses every widget, and changes in a way that uses every kind of patch.
    #[allow(clippy::too_many_lines)] // One long list, with every widget.
    fn view(&self, model: &Model) -> Node<Change> {
        let rows = if model.changed {
            ["b", "c", "a", "new"]
        } else {
            ["a", "b", "c", "old"]
        };
        let list = List::new(
            rows,
            |r| *r,
            |r| {
                Row::new()
                    .child(Icon::new(IconName::Note, ""))
                    .child(Text::new(r).headline())
            },
        )
        .on_delete(|_| Change)
        .action("Star", IconName::Star, |_| Change);
        // The layout changes too, and not only what is shown.
        let price = Text::new("Price");
        let price = Row::new()
            .gap(Gap::Small)
            .align(Align::End)
            .child(if model.changed {
                price.fill()
            } else {
                price.into()
            })
            .child(Text::new("5"));
        let form = Column::new()
            .gap(if model.changed { Gap::Large } else { Gap::None })
            .align(Align::Center)
            .child(Text::new(if model.changed { "After" } else { "Before" }).title())
            .child(Text::new("Body"))
            .child(Text::new("Caption").caption())
            .child(TextField::new("Name", "Ünï \"quoted\"\n", |_| Change).multiline())
            .child(
                TextField::new("Email", "", |_| Change)
                    .kind(FieldKind::Email)
                    .error(model.changed.then_some("Write your email")),
            )
            .child(
                TextField::new("Town", "P", |_| Change).suggestions(
                    if model.changed {
                        &["Paro", "Punakha"][..]
                    } else {
                        &[]
                    }
                    .iter()
                    .copied(),
                    |_| Change,
                ),
            )
            .child(
                Button::new("Save", Change)
                    .disabled(model.changed)
                    .primary()
                    .icon(IconName::Edit),
            )
            .child(Button::new("Delete", Change).destructive())
            .child(Button::new("Open", Change).content(Text::new("Content")))
            .child(price)
            .child(Image::new("https://example.com/a.png", "Apples").ratio(16, 9))
            .child(Image::new(b"GIF", "").small())
            .child(Video::new(
                if model.changed {
                    "https://example.com/b.mp4"
                } else {
                    "https://example.com/a.mp4"
                },
                "How to brew",
            ))
            .child(Toggle::new("Gift", model.changed, |_| Change))
            .child(Checkbox::new("Agree", model.changed, |_| Change))
            .child(Stepper::new(
                "Guests",
                if model.changed { 3 } else { 2 },
                1..=8,
                |_| Change,
            ))
            .child(Stepper::new("Packs", 1, 1..=9, |_| Change).compact())
            .child(
                DatePicker::new("Day", model.changed.then(|| day(24)), |_| Change)
                    .range(day(2)..day(31))
                    .error((!model.changed).then_some("Choose a day")),
            )
            .child(DatePicker::new("Birthday", Some(day(1)), |_| Change))
            .child(
                DateRangePicker::new("Stay", model.changed.then(|| day(24)..=day(26)), |_| Change)
                    .names("Arrival", "Departure")
                    .range(day(2)..=day(30))
                    .error((!model.changed).then_some("Choose your days")),
            )
            .child(
                TimePicker::new("Time", model.changed.then(|| time(9, 5)), |_| Change)
                    .error((!model.changed).then_some("Choose a time")),
            )
            .child(Text::date(day(if model.changed { 24 } else { 1 })).caption())
            .child(Text::time(time(14, 30)))
            .child(
                Select::new("Size", ["S", "L"], model.changed.then_some(1), |_| Change)
                    .error((!model.changed).then_some("Choose a size")),
            )
            .child(
                MultiSelect::new(
                    "Extras",
                    ["Milk", "Sugar"],
                    if model.changed { vec![0, 1] } else { vec![] },
                    |_| Change,
                )
                .error((!model.changed).then_some("Choose an extra")),
            )
            .child(
                Accordion::new(Some(usize::from(model.changed)), |_| Change)
                    .section("Delivery", Text::new("Two days"))
                    .section("Returns", Text::new("30 days")),
            )
            .child(Animated::changing(
                if model.changed { "2" } else { "1" },
                Transition::Slide,
                Text::new("Count"),
            ))
            .child(Animated::visible(
                model.changed,
                Transition::Scale,
                Text::new("Shown"),
            ))
            .child(
                Grid::new(if model.changed { 3 } else { 2 })
                    .gap(Gap::Small)
                    .child(Card::new(Text::new("Plain")))
                    .child(Card::new(Text::new("Tea")).on_press("Open tea", Change))
                    .wide(2, Card::new(Icon::new(IconName::Expand, "More"))),
            );
        Tabs::new(0, |_| Change)
            .tab(
                "List",
                IconName::List,
                Navigation::new(
                    Screen::new("Items", list)
                        .search("Find", if model.changed { "b" } else { "" }, |_| Change)
                        .toolbar(Button::new("Add", Change).icon(IconName::Add)),
                    |_| Change,
                )
                .push(
                    "form",
                    if model.changed {
                        Screen::new("Form", form)
                            .sheet(Screen::new("Help", Text::new("How to")), Change)
                            .alert(
                                Alert::new("Delete it?", "Keep", Change)
                                    .message("For ever.")
                                    .action(Button::new("Delete", Change).destructive()),
                            )
                    } else {
                        Screen::new("Form", form)
                    },
                ),
            )
            .tab(
                "Icons",
                IconName::Settings,
                Row::new()
                    .child(Icon::new(IconName::Delete, "Bin"))
                    .child(Icon::new(IconName::Search, "Find"))
                    .child(Icon::new(IconName::Cart, "Cart"))
                    .child(Icon::new(IconName::Filter, "Filter")),
            )
            .badge(if model.changed { 3 } else { 0 })
            .into()
    }
}

const fn day(day: u8) -> Date {
    Date::new(2026, 12, day).unwrap()
}

const fn time(hour: u8, minute: u8) -> Time {
    Time::new(hour, minute).unwrap()
}

fn fixture(name: &str) -> String {
    format!(
        "{}/../swift/EveryrustUI/Tests/EveryrustUITests/Fixtures/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn check(name: &str, reply: &[u8]) {
    let reply: Value = serde_json::from_slice(reply).unwrap();
    let actual = serde_json::to_string_pretty(&reply).unwrap() + "\n";
    let path = fixture(name);
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), actual, "{name}");
}

#[test]
fn replies_match_the_fixtures() {
    let theme = Theme::new()
        .accent(Color::hex(0x003A_56C5))
        .buttons(Corners::Square);
    let mut host = Host::<Gallery>::default().theme(theme);
    check("start", &host.start());
    // Node 1 is the tab bar.
    let event = br#"{"node":1,"action":{"type":"select","index":0}}"#;
    check("change", &host.dispatch(event));
}

#[test]
fn events_from_the_renderer_can_be_read() {
    let events: Vec<UiEvent> = serde_json::from_str(include_str!(
        "../../swift/EveryrustUI/Tests/EveryrustUITests/Fixtures/events.json"
    ))
    .unwrap();
    let actions: Vec<_> = events.into_iter().map(|e| e.action).collect();
    assert_eq!(
        actions,
        [
            Action::Press,
            Action::Change { text: "ü".into() },
            Action::Select { index: 2 },
            Action::Back { depth: 1 },
            Action::Delete { row: 9 },
            Action::RowAction { row: 9, index: 1 },
            Action::Resize { width: 834 },
            Action::Toggle { on: true },
            Action::Step { value: 3 },
            Action::PickDate { date: day(24) },
            Action::PickTime { time: time(9, 5) },
            Action::PickDates {
                first: day(24),
                last: day(26),
            },
            Action::Close,
            Action::Phase { foreground: false },
            Action::Online { online: false },
            Action::Link {
                url: "https://example.com/a?b=c".into()
            },
            Action::Background {
                name: "refresh".into()
            },
            Action::BackgroundEnded {
                name: "refresh".into()
            },
        ]
    );
}

/// Shows how wide it is, and counts how often it was told.
#[derive(Default)]
struct Adaptive;

impl App for Adaptive {
    type Event = Width;
    type Model = (Width, u32);
    type ViewModel = Node<Width>;
    type Effect = UiEffect;

    fn update(&self, width: Width, model: &mut Self::Model) -> Command<UiEffect, Width> {
        *model = (width, model.1 + 1);
        render()
    }

    fn view(&self, (width, count): &Self::Model) -> Node<Width> {
        Text::new(format!("{width:?} {count}")).into()
    }
}

#[test]
fn an_app_is_told_only_when_the_kind_of_width_changes() {
    let mut host = Host::<Adaptive>::default().on_width(|width| width);
    host.start();
    let mut shown = |width: u32| -> Option<String> {
        let event = format!(r#"{{"node":1,"action":{{"type":"resize","width":{width}}}}}"#);
        let reply: Value = serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap();
        assert_eq!(reply["error"], Value::Null);
        let text = reply["patches"].get(0)?["widget"]["value"].as_str()?;
        Some(text.to_owned())
    };
    assert_eq!(shown(390), None);
    assert_eq!(shown(767), None);
    assert_eq!(shown(768).as_deref(), Some("Wide 1"));
    assert_eq!(shown(1200), None);
    assert_eq!(shown(500).as_deref(), Some("Narrow 2"));
}

/// Writes down what it was told.
#[derive(Default)]
struct Told;

impl App for Told {
    type Event = String;
    type Model = Vec<String>;
    type ViewModel = Node<String>;
    type Effect = UiEffect;

    fn update(&self, event: String, model: &mut Vec<String>) -> Command<UiEffect, String> {
        model.push(event);
        render()
    }

    fn view(&self, model: &Vec<String>) -> Node<String> {
        Text::new(model.join(", ")).into()
    }
}

#[test]
fn an_app_is_told_when_the_user_leaves_and_opens_a_link() {
    let mut host = Host::<Told>::default()
        .on_phase(|phase| format!("{phase:?}"))
        .on_online(|online| format!("online {online}"))
        .on_link(|link| link.path().join("+"))
        .on_background(|time| format!("{time:?}"));
    host.start();
    let mut send = |action: &str| -> Value {
        let event = format!(r#"{{"node":1,"action":{{{action}}}}}"#);
        serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap()
    };
    for foreground in [true, false, false, true] {
        send(&format!(r#""type":"phase","foreground":{foreground}"#));
    }
    for online in [true, false, false, true] {
        send(&format!(r#""type":"online","online":{online}"#));
    }
    let reply = send(r#""type":"link","url":"shop://teas/mint""#);
    assert_eq!(
        reply["patches"][0]["widget"]["value"],
        "Background, Foreground, online false, online true, teas+mint"
    );
    let reply = send(r#""type":"link","url":"teas""#);
    assert!(reply["error"].as_str().unwrap().contains("not a link"));
    send(r#""type":"background","name":"refresh""#);
    let reply = send(r#""type":"backgroundEnded","name":"refresh""#);
    assert!(
        reply["patches"][0]["widget"]["value"]
            .as_str()
            .unwrap()
            .ends_with(r#"teas+mint, Started("refresh"), Ended("refresh")"#)
    );
}

/// What the platforms send when they start the Rust code for work in the background, and the user
/// opens the app later.
#[test]
fn an_app_started_in_the_background_is_not_on_screen_until_the_ui_opens() {
    let mut host = Host::<Told>::default()
        .on_start("start".into())
        .on_phase(|phase| format!("{phase:?}"))
        .on_background(|time| format!("{time:?}"));
    host.start();
    let mut send = |action: &str| -> Value {
        let event = format!(r#"{{"node":1,"action":{{{action}}}}}"#);
        serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap()
    };
    send(r#""type":"phase","foreground":false"#);
    send(r#""type":"background","name":"refresh""#);
    let reply = send(r#""type":"phase","foreground":true"#);
    assert_eq!(
        reply["patches"][0]["widget"]["value"],
        r#"start, Background, Started("refresh"), Foreground"#
    );
}

#[test]
fn an_app_without_work_in_the_background_says_so() {
    let mut host = Host::<Told>::default();
    host.start();
    for kind in ["background", "backgroundEnded"] {
        let event = format!(r#"{{"node":1,"action":{{"type":"{kind}","name":"refresh"}}}}"#);
        let reply: Value = serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap();
        assert!(reply["error"].as_str().unwrap().contains("no `background`"));
    }
}

const SHOP: Database = Database::new("shop", &["CREATE TABLE tea (id INTEGER PRIMARY KEY)"]);

/// Asks for every kind of effect, and shows the results as text.
#[derive(Default)]
struct Effects;

/// One value of each type that a column can have.
type Everything = (i64, f64, String, Vec<u8>, Option<i64>);

enum Got {
    Started,
    Http(everyrust_ui::http::Result<everyrust_ui::http::Response<Vec<u8>>>),
    Data(&'static str, DataResult),
    Exists(StatusResult),
    Keys(ListResult),
    Now(Now),
    Secret(Result<Option<Vec<u8>>, SecureStorageError>),
    Changed(Result<(), SecureStorageError>),
    Rows(Result<Vec<Everything>, DatabaseError>),
    Counts(Result<Vec<u64>, DatabaseError>),
    Pressed(&'static str),
}

impl App for Effects {
    type Event = Got;
    type Model = Vec<String>;
    type ViewModel = Node<Got>;
    type Effect = UiEffect;

    fn update(&self, event: Got, model: &mut Vec<String>) -> Command<UiEffect, Got> {
        model.push(match event {
            Got::Started => {
                return Command::all([
                    Http::post("https://example.com/notes?q=1")
                        .header("x-test", "yes")
                        .body_bytes([0, 255])
                        .build()
                        .then_send(Got::Http),
                    Storage::get("a").then_send(|r| Got::Data("get", r)),
                    Storage::set("a", vec![0, 255]).then_send(|r| Got::Data("set", r)),
                    Storage::delete("a").then_send(|r| Got::Data("delete", r)),
                    Storage::exists("a").then_send(Got::Exists),
                    Storage::list_keys("n", 0).then_send(Got::Keys),
                    // This one fails.
                    Storage::get("b").then_send(|r| Got::Data("get", r)),
                    Http::get("https://example.com")
                        .build()
                        .then_send(Got::Http),
                    Clock::now().then_send(Got::Now),
                    SecureStorage::set("token", vec![0, 255]).then_send(Got::Changed),
                    SecureStorage::get("token").then_send(Got::Secret),
                    // This one fails.
                    SecureStorage::delete("token").then_send(Got::Changed),
                    SHOP.query(
                        "SELECT ?, ?, ?, ?, ?",
                        params![i64::MAX, 5.0, "ཀ", vec![0_u8, 255], None::<i64>],
                    )
                    .then_send(Got::Rows),
                    // This one breaks a rule.
                    SHOP.transaction([
                        Statement::new("DELETE FROM tea", params![]),
                        Statement::new("INSERT INTO tea VALUES (?)", params![true]),
                    ])
                    .then_send(Got::Counts),
                    Message::new("Saved")
                        .action("View", Got::Pressed("view"))
                        .show(),
                    Message::new("Copied").show(),
                    Message::new("Note deleted")
                        .action("Undo", Got::Pressed("undo"))
                        .show(),
                ]);
            }
            Got::Http(Ok(mut response)) => {
                let body = response.take_body().unwrap();
                let header = response.header("x-reply").unwrap().to_str().unwrap();
                format!("{} {header} {body:?}", response.status())
            }
            Got::Http(Err(error)) => error.to_string(),
            Got::Data(name, Err(error)) => format!("{name} {error}"),
            Got::Data(name, result) => format!("{name} {:?}", result.unwrap()),
            Got::Exists(result) => format!("exists {}", result.unwrap()),
            Got::Keys(result) => format!("{:?}", result.unwrap()),
            Got::Now(now) => format!("{} {}", now.date, now.time),
            Got::Secret(result) => format!("secret {:?}", result.unwrap()),
            Got::Changed(result) => format!("changed {result:?}"),
            Got::Rows(result) => format!("rows {result:?}"),
            Got::Counts(result) => format!("counts {result:?}"),
            Got::Pressed(label) => format!("pressed {label}"),
        });
        render()
    }

    fn view(&self, model: &Vec<String>) -> Node<Got> {
        Text::new(model.join("\n")).into()
    }
}

#[test]
fn effects_match_the_fixtures() {
    let mut host = Host::<Effects>::default().on_start(Got::Started);
    check("effects", &host.start());

    let results = std::fs::read_to_string(fixture("results")).unwrap();
    let results: Vec<Value> = serde_json::from_str(&results).unwrap();
    let mut text = Value::Null;
    for result in &results {
        let reply = host.resolve(result.to_string().as_bytes());
        let reply: Value = serde_json::from_slice(&reply).unwrap();
        assert_eq!(reply["error"], Value::Null, "{result}");
        // A message that went away is not an event.
        if let Some(patch) = reply["patches"].get(0) {
            text = patch["widget"]["value"].clone();
        }
    }
    let text = text.as_str().unwrap();
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [
            "200 OK ok [0, 255]",
            "get Some([0, 255])",
            "set None",
            "delete Some([])",
            "exists true",
            "([\"n1\", \"n2\"], 0)",
            "get IO error: disk full",
            "Timeout",
            "2026-12-24 14:30",
            "changed Ok(())",
            "secret Some([0, 255])",
            "changed Err(Failed(\"locked\"))",
            "rows Ok([(9223372036854775807, 5.0, \"ཀ\", [0, 255], None)])",
            "counts Err(Constraint(\"NOT NULL\"))",
            "pressed undo",
        ]
    );

    // Each effect has one result, and the start event is sent once.
    let again = host.resolve(results[0].to_string().as_bytes());
    let again: Value = serde_json::from_slice(&again).unwrap();
    assert_eq!(again["error"], "no effect with the id 1 waits for a result");
    let restart: Value = serde_json::from_slice(&host.start()).unwrap();
    assert_eq!(restart["effects"], serde_json::json!([]));
}

#[test]
fn a_wrong_kind_of_result_is_an_error_for_the_app_and_not_a_panic() {
    let mut host = Host::<Effects>::default().on_start(Got::Started);
    host.start();
    for id in [1, 2, 10, 13, 14] {
        let result = format!(r#"{{"id":{id},"result":{{"type":"keys","keys":[]}}}}"#);
        let reply = String::from_utf8(host.resolve(result.as_bytes())).unwrap();
        assert!(reply.contains("the wrong kind of answer"), "{reply}");
    }
    // There is nothing to tell the app, so only the native side gets an error.
    for id in [9, 15] {
        let result = format!(r#"{{"id":{id},"result":{{"type":"keys","keys":[]}}}}"#);
        let reply: Value = serde_json::from_slice(&host.resolve(result.as_bytes())).unwrap();
        let error = format!("no effect with the id {id} waits for a result");
        assert_eq!(reply["error"], error);
    }
}

#[test]
fn a_day_outside_of_the_range_is_refused() {
    let mut host = Host::<Gallery>::default();
    let start: Value = serde_json::from_slice(&host.start()).unwrap();
    let id = find(&start["patches"][0]["node"], "Day").unwrap();
    let mut pick = |date: &str| -> Value {
        let event = format!(r#"{{"node":{id},"action":{{"type":"pickDate","date":"{date}"}}}}"#);
        serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap()
    };
    for date in ["2026-12-01", "2026-12-31"] {
        let error = format!("node {id} does not support the action");
        assert_eq!(pick(date)["error"], error, "{date}");
    }
    assert!(pick("2026-02-30")["error"].is_string());
    assert_eq!(pick("2026-12-30")["error"], Value::Null);
}

#[test]
fn days_outside_of_the_range_or_in_the_wrong_order_are_refused() {
    let mut host = Host::<Gallery>::default();
    let start: Value = serde_json::from_slice(&host.start()).unwrap();
    let id = find(&start["patches"][0]["node"], "Stay").unwrap();
    let mut pick = |first: u8, last: u8| -> Value {
        let action =
            serde_json::json!({ "type": "pickDates", "first": day(first), "last": day(last) });
        let event = serde_json::json!({ "node": id, "action": action }).to_string();
        serde_json::from_slice(&host.dispatch(event.as_bytes())).unwrap()
    };
    for (first, last) in [(1, 5), (5, 31), (6, 5)] {
        let error = format!("node {id} does not support the action");
        assert_eq!(pick(first, last)["error"], error, "{first} {last}");
    }
    for (first, last) in [(2, 30), (5, 5)] {
        assert_eq!(pick(first, last)["error"], Value::Null);
    }
}

/// The id of the node with this label.
fn find(node: &Value, label: &str) -> Option<u64> {
    if node["widget"]["label"] == label {
        return node["id"].as_u64();
    }
    let children = node["children"].as_array()?;
    children.iter().find_map(|child| find(child, label))
}

/// Asks a plugin for something, and shows its view.
#[derive(Default)]
struct WithPlugin;

#[derive(Serialize, Deserialize)]
struct Double {
    number: i32,
}

impl Call for Double {
    const NAME: &'static str = "test.double";
    type Output = i32;
}

#[derive(Serialize, Deserialize)]
struct Dial {
    label: String,
}

impl NativeView for Dial {
    const NAME: &'static str = "test.dial";
    type Event = i32;
}

#[derive(Debug)]
#[allow(dead_code)] // The test reads the fields as text.
enum Turn {
    Started,
    Doubled(Result<i32, PluginError>),
    Turned(i32),
}

impl App for WithPlugin {
    type Event = Turn;
    type Model = Vec<String>;
    type ViewModel = Node<Turn>;
    type Effect = UiEffect;

    fn update(&self, event: Turn, model: &mut Vec<String>) -> Command<UiEffect, Turn> {
        if matches!(event, Turn::Started) {
            let double = |number| plugin::request(Double { number }).then_send(Turn::Doubled);
            return Command::all([double(21), double(1), double(2), double(3), double(4)]);
        }
        model.push(format!("{event:?}"));
        render()
    }

    fn view(&self, model: &Vec<String>) -> Node<Turn> {
        let dial = Dial {
            label: "Volume".into(),
        };
        Column::new()
            .child(plugin::node(&dial, Turn::Turned))
            .child(Text::new(model.join("\n")))
            .into()
    }
}

#[test]
fn plugins_match_the_fixtures() {
    let mut host = Host::<WithPlugin>::default().on_start(Turn::Started);
    check("plugin", &host.start());

    // What the plugins in the Swift and Kotlin tests make of it.
    let replies = std::fs::read_to_string(fixture("pluginReplies")).unwrap();
    let replies: Value = serde_json::from_str(&replies).unwrap();
    let mut text = Value::Null;
    let mut read = |reply: Vec<u8>| {
        let reply: Value = serde_json::from_slice(&reply).unwrap();
        assert_eq!(reply["error"], Value::Null);
        text = reply["patches"][0]["widget"]["value"].clone();
    };
    for result in replies["results"].as_array().unwrap() {
        read(host.resolve(result.to_string().as_bytes()));
    }
    read(host.dispatch(replies["event"].to_string().as_bytes()));
    assert_eq!(
        text.as_str().unwrap().lines().collect::<Vec<_>>(),
        [
            "Doubled(Ok(42))",
            "Doubled(Err(Unavailable))",
            "Doubled(Err(Failed(\"too small\")))",
            "Doubled(Err(Denied))",
            "Turned(7)",
        ]
    );

    let wrong = br#"{"id":5,"result":{"type":"plugin","output":"\"x\""}}"#;
    let reply = String::from_utf8(host.resolve(wrong)).unwrap();
    assert!(reply.contains("test.double gave a wrong answer"), "{reply}");
    let wrong = br#"{"node":5,"action":{"type":"plugin","output":"{}"}}"#;
    let reply: Value = serde_json::from_slice(&host.dispatch(wrong)).unwrap();
    assert!(reply["error"].as_str().unwrap().contains("could not read"));
}
