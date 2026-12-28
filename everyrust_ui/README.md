# Everyrust UI

Write your app's UI in Rust, and have it drawn by the platform's own components.

```text
view() → tree of nodes → diff → patches → SwiftUI, Compose or HTML
                                        events ←
update() → effects → HTTP, storage and clock of the platform
                  results ←
```

- **Widgets:** `Text`, `Button`, `TextField`, `Icon`, `Row`, `Column`, `List`,
  `Tabs`, `Navigation`, `Screen`, `Image`, `Video`, `Toggle`, `Checkbox`, `Stepper`,
  `DatePicker`, `DateRangePicker`, `TimePicker`, `Select`, `MultiSelect`, `Card`, `Accordion`, `Grid`, `Alert`,
  `Animated`.
- **Always native:** a widget is the platform's own control, or is made of its own parts
  if it has none. Nothing is drawn to look like another platform.
- **Meaning, not looks:** a button is `primary()`, not blue. The renderer picks
  the platform's style: Liquid Glass on iOS 26 and later, Material 3 on Android.
  A `primary()` button in a toolbar is a floating action button on Android. On Android
  and in a browser, tabs are at the bottom of a phone and at the side of a wide window.
- **Layout:** see [below](#layout).
- **Keys:** give items that move or disappear a key that is unique in their
  parent. The native control then follows the item.

The renderers are in [`swift/EveryrustUI`](../swift/EveryrustUI) and
[`android/everyrust-ui`](../android/everyrust-ui), and get JSON. The one for browsers
is in Rust, in [`src/web`](./src/web), and is a part of the app's WebAssembly module.
[`examples/notes-native`](../examples/notes-native) is an app that uses all three.

## Layout

```rust
Column::new()
    .gap(Gap::Large)
    .child(Text::new("My shop").title())
    .child(
        Row::new()
            .child(Text::new("Apples: 3").fill())
            .child(Button::new("Add", Event::AddPressed)),
    )
```

- **`gap`** is the space between the children of a `Row` or `Column`: `None`, `Small`,
  `Standard` or `Large`. Each platform has its own `Standard`.
- **`align`** is where the children are: `Start`, `Center` or `End`. In a `Column` that is
  from side to side, and in a `Row` from top to bottom.
- **`fill`** takes all the free width. Above, it pushes the button to the other side. On a
  button in a `Column`, it makes the button as wide as the column. Children of a `Row`
  that all fill are equally wide. Nothing fills the height yet.

Text that can be long should fill if something comes after it in a `Row`.

### More room

An app can arrange its screens in another way if the window is wide. Ask for an event,
and keep the `Width` in the model:

```rust
everyrust_ui::export_app!(Shop, start = Event::Started, width = Event::WidthChanged);

// In `update`:
Event::WidthChanged(width) => model.width = width,

// In `view`:
if model.width.is_wide() {
    Row::new().child(products(model)).child(cart(model)).into()
} else {
    Column::new().child(products(model)).child(cart(model)).into()
}
```

- The app starts `Narrow`, and gets the event only if that changes. A window is `Wide`
  from 768 points, `dp` or CSS pixels.
- It is about the window and not the device. A tablet that shows two apps can be narrow,
  and a phone that is held sideways can be wide.
- What is next to a `List` in a `Row` scrolls on its own. In a browser, it stays in place
  while the page scrolls.
- A field that moves to another place in the tree is a new field, so it loses the
  keyboard focus. Its text is in the model and stays.

## Images, switches, sheets and alerts

A `Video` is in the platform's own player, which has the buttons and full screen. It starts when
the user presses play. Use a file that all platforms can play, such as MP4 with H.264:

```rust
Video::new("https://example.com/brew.mp4", "How to brew tea").ratio(16, 9)
```

```rust
let content = Column::new()
    .child(Image::new(&tea.photo_url, "A cup of tea").ratio(16, 9))
    .child(Toggle::new("Gift", model.is_gift, Event::GiftChanged))
    .child(Button::new("Order", Event::OrderPressed).primary());

let mut screen = Screen::new("Tea", content);
if model.is_ordering {
    screen = screen.sheet(Screen::new("Your order", order(model)), Event::OrderClosed);
}
if model.is_asking {
    screen = screen.alert(
        Alert::new("Empty the cart?", "Keep", Event::AskClosed)
            .action(Button::new("Empty", Event::CartEmptied).destructive()),
    );
}
```

- **An image** comes from an `https` URL, or from a file in the app with
  `include_bytes!("../assets/tea.jpg")`. Such files are for a few small images, because
  each one is sent to the platform whenever a screen with it opens. PNG, JPEG, GIF and
  WebP work everywhere. GIF and WebP files move only in browsers.
- **Its size** is `small()`, `medium()`, or all the free width with `ratio(…)`. It has that
  size before it is loaded, so nothing jumps. An image that can't be loaded stays gray.
- **A sheet and an alert** are open as long as `view` has them. When the user closes one,
  the app receives the event, and decides. If it changes nothing, it stays open.
- Put an alert on the screen that is in front: on the sheet's screen while a sheet is
  open.

## Cards and grids

```rust
let cards = teas.iter().map(|tea| {
    let content = Column::new()
        .child(Image::new(&tea.photo_url, "").ratio(3, 2))
        .child(Text::new(&tea.name).headline());
    Card::new(content).on_press(&tea.name, Event::TeaOpened(tea.id))
});
Grid::new(if model.width.is_wide() { 4 } else { 2 }).children(cards)
```

- **A card** is a surface around one thing. With `on_press`, all of it is a button, so put
  no other buttons or fields in it. Assistive technology reads the label.
- **A grid** has columns of the same width. Cards in a row are equally high. It draws all
  its children at once, so use a `List` for hundreds of things.
- **A wide cell** takes several columns: `.wide(2, card)`. If it does not fit in the row, it
  starts the next one.

## Animations

The app says what comes, goes or changes, and how. The platform draws each frame, and Rust sends
nothing while it moves:

```rust
Animated::visible(model.is_saved, Transition::Fade, Text::new("Saved"))
Animated::changing(count.to_string(), Transition::Slide, Text::new(format!("{count} packs")))
```

- **`visible`** shows the content while it is true. It comes and goes with the transition.
  While it is false, it takes no space, and its row or column has no gap for it. The space
  closes when the content has left.
- **`changing`** replaces the content with an animation each time the value is another one.
  The old content leaves while the new one comes. A change with the same value is at once.
- **The transition** is `Fade`, `Slide` (in from below, out at the top) or `Scale`. The platform
  decides how long it takes and how it moves: SwiftUI transitions on iOS, `AnimatedVisibility`
  and `AnimatedContent` with the springs of Material 3 on Android, and CSS transitions in a
  browser.
- If the user asked for less movement, it only fades on iOS and changes at once in a browser.
  On Android, it follows the setting for the speed of animations.
- Screens, sheets, alerts, sections and the rows of a list already move as the platform has it.

## Accordions

```rust
Accordion::new(model.section, Event::SectionChanged)
    .section("Delivery", Text::new("It takes two days."))
    .section("Returns", Text::new("Send it back in 30 days."))
```

- One section is open at a time, or none. The app gives and gets its index as an
  `Option<usize>`.
- It is a `DisclosureGroup` on iOS, `<details>` in a browser, and a list item that shows more
  below it on Android, because Material has no accordion.
- The content of closed sections is sent to the platform too, so keep it small.

## Forms

```rust
let problem = (model.is_checked && !model.email.contains('@')).then_some("Write your email");

Column::new()
    .child(
        TextField::new("Email", &model.email, Event::EmailChanged)
            .kind(FieldKind::Email)
            .error(problem),
    )
    .child(Button::new("Send", Event::SendPressed).primary().disabled(model.is_sending))
```

- **`kind`** is what the field is for: `Text`, `Name`, `Email`, `Phone`, `Address` or
  `Number`. It picks the keyboard, and lets the platform offer what it knows about the
  user. The user can still paste any text, so the app has to check it.
- **`error`** is shown below the field, in red. The app decides when. A good moment is
  after the user presses the button for the first time.
- **`disabled`** makes a button gray. Pressing it sends no event. For a form that isn't
  complete, errors are better, because a gray button doesn't say what is missing.
- The label is always visible, also when the field has text.

```rust
Column::new()
    .child(Select::new("Size", ["Small", "Large"], model.size, Event::SizeChosen).error(problem))
    .child(Checkbox::new("I agree", model.agrees, Event::AgreeChanged))
```

- **`Select`** is a menu with one choice. The app gives and gets the index of the option,
  and `None` means that nothing is chosen yet.
- **`MultiSelect`** is a menu with any number of choices, and stays open while the user
  chooses. The app gives and gets all their indexes: `Event::ExtrasChosen(Vec<usize>)`.
- **`Checkbox`** is for agreeing, or for choosing several things. For a setting that changes
  something at once, use `Toggle`. iOS has no checkbox, so both are a switch there.

```rust
Stepper::new("Guests", model.guests, 1..=8, Event::GuestsChanged)
```

- **`Stepper`** is a small number with buttons for one less and one more. It never sends a
  number outside of its range, and the button at the limit is off. In a browser, the user
  can also write the number.
- With **`compact()`** it has no visible label, for a row that already says what it is
  about. A screen reader still says the label.
- It is a `Stepper` on iOS and an `<input type="number">` in a browser. Material has none, so
  it is made of Material's icon buttons on Android.

### How a form looks on iOS

When the content of a screen or a sheet is a `Column` with a field, a menu, a switch or a
date picker, iOS shows it as a `Form`, as in the Settings app. The app does nothing for it:

- Controls next to each other are the rows of one group, with the label at the left and the
  value at the right. Several lines of text have the label above them.
- A `headline` or `title` before a control is the header of its group, and a `caption` after
  a group is the small text below it.
- Buttons that aren't primary are rows too. Images, cards, primary buttons and everything
  else are between the groups.
- Suggestions are rows below their field.

A `Stepper` alone doesn't make a form, because it is also on pages about a product. Controls
inside a `Row`, or in a column with a `List`, stay as the app lays them out.

### Dates and times

```rust
let mut day = DatePicker::new("Delivery day", model.day, Event::DayChosen).error(problem);
if let Some(today) = model.today {
    day = day.range(today.add_days(1)..=today.add_days(30));
}
Column::new()
    .child(day)
    .child(TimePicker::new("Time", model.time, Event::TimeChosen))
    .child(Text::date(order.day))
```

- **`Date`** is a day such as 24 December 2026, and **`Time`** is a time such as 14:30. They
  have no time zone, so a day stays the same day when the user travels. With `serde` they
  are `"2026-12-24"` and `"14:30"`.
- **A picker** gives and gets an `Option`, and `None` means that nothing is chosen yet. The
  user can choose something else, but not go back to nothing.
- **`range`** takes `today..`, `..=today` or `first..=last`. The event never has another day.
  A `TimePicker` has no range, so check the time and show an `error`.
- It is a `DatePicker` on iOS, a field with Material's dialog on Android, and an
  `<input type="date">` or `"time"` in a browser. The one on iOS can't be empty, so there
  is a button before the first choice, which starts with today or now.
- **`Text::date`** and **`Text::time`** write it as the user does, such as "Dec 24, 2026" and
  "2:30 PM". They are texts of their own: a date can't be a part of a sentence yet.

For a first and a last day, such as for a journey:

```rust
DateRangePicker::new("Your stay", model.stay.clone(), Event::StayChosen)
    .names("Arrival", "Departure")
    .range(today..)
```

- The app gives an `Option<RangeInclusive<Date>>` and gets a `RangeInclusive<Date>`, so it
  always has both days. The last one is never before the first, but can be the same day.
- On Android it is Material's calendar for a range, which has its own words for the two days.
  iOS and browsers have no such control, so there it is two of their date pickers.
- With two pickers, the first choice sets both days. If the user moves the first day after
  the last one, the last one moves too.

Ask for the date and time where the user is in `update`:

```rust,ignore
Event::OrderPressed => return Clock::now().then_send(Event::ClockRead),
Event::ClockRead(now) => model.today = Some(now.date),
```

An app can stay open for days, so ask again when it matters, such as when a form opens.

### Suggestions

A field can suggest what to write, in a list that floats below it:

```rust
TextField::new("Town", &model.town, Event::TownChanged)
    .suggestions(towns(&model.town), Event::TownChosen)

// In `update`, with the same function:
Event::TownChosen(index) => model.town = towns(&model.town)[index].clone(),
```

- The app decides what fits the text, and an empty list is not shown. The user can always
  write something else.
- Give a short list. All of it is sent after each letter.
- On iOS, the field has to be in a `Screen`, and not in a row of a `List`.

## Tabs

```rust
Tabs::new(model.tab, Event::TabSelected)
    .tab("Teas", IconName::List, teas(model))
    .tab("Cart", IconName::Cart, cart(model))
    .badge(model.cart.count())
```

- **`badge`** is a number on the tab before it, for things that wait there. Nothing is shown
  for 0. It is the badge of the platform, and a screen reader says it with the title.

## Search

```rust
Screen::new("Teas", results).search("Name or country", &model.text, Event::Searched)
```

- It is the search bar of the platform, with an icon and a button to clear it. It is below
  the title, or next to it in a wide browser window.
- The event has the whole text after each letter. The app decides what to show for it, and
  what to say if there is nothing.
- On an iPhone, the title of such a screen is small until the user pulls the screen down.
  This is how iOS does it.

## Buttons for a row

```rust
List::new(&model.notes, |note| note.id.to_string(), row)
    .on_delete(Event::NoteDeleted)
    .action("Star", IconName::Star, Event::NoteStarred)
```

- On iOS, the user swipes the row to the side to see them. On Android, they are in a menu at
  the end of the row. In a browser they are always visible. The event gets the key of the row.
- All rows have the same buttons. There is room for two or three.
- Many people never find them on iOS, so put the action in another place too.

## Theme

The look of the whole app is in one place, and a platform can have exceptions:

```rust
fn theme() -> Theme {
    Theme::new()
        .accent(Color::hex(0x3A56C5))
        .buttons(Corners::Square)
        .on_web(|theme| theme.buttons(Corners::Round))
}

everyrust_ui::export_app!(Shop, theme = theme());
```

- **`accent`** is the colour of primary buttons, and of what the user can press or has
  chosen. Primary buttons have exactly this colour. Text gets a darker or lighter one if
  people couldn't read it otherwise, also in dark mode.
- **`buttons`** is the corners: `Square`, `Rounded`, `Round`, or `Platform`. On iOS and
  Android only primary buttons have a shape that is always visible. iOS keeps its own
  shape and label colour for buttons in a toolbar.
- **`on_ios`, `on_android`, `on_web`** change the theme on one platform.
- What you don't set stays as the platform has it. On Android 12 and later, that is the
  colours that the user chose. The theme can't change while the app runs.

For rules about your own widgets, write a function, such as
`fn app_button(label: &str, event: Event) -> Button<Event>`. An app from `everyrust new`
has some in `ui`.

## In the browser

- `export_app!` starts the app in the page's `<body>` when the module is loaded.
- Each `Navigation` screen has an entry in the browser's history, so the back button
  closes the screen. The address doesn't change then, but a
  [link](../docs/links.md) can open a screen.
- The page can change more than the theme: set the colours in [`style.css`](./src/web/style.css) from
  your own style sheet. They follow the light or dark mode.
- A server that you call has to allow it with CORS headers.
- Storage is IndexedDB, for each address and app. A browser can delete it, for example
  if space is short. Two open tabs don't know about each other's changes, so the last
  write of a key wins.

## Short messages

Say that something was done, with a text that goes away by itself:

```rust,ignore
Event::NoteDeleted(id) => {
    let note = model.delete(id);
    return render().and(
        Message::new("Note deleted")
            .action("Undo", Event::UndoPressed(note))
            .show(),
    );
}
```

- A message stays for 4 seconds, or 10 if it has a button. A new one takes its place. The
  app gets an event only if the user presses the button.
- On Android it is Material's snackbar, in a `Screen`, which ends above it for that time.
- Apple has no control for it. On iOS 26.1 and later, it is in the bar above the tabs, if
  `Tabs` are the root of the app.
- With an older iOS or without tabs, an iPhone only vibrates and a screen reader says the
  text, but **there is no button**.
- Browsers have no control for it either. It is a popover, which looks as the browser draws
  it, and it waits while the pointer or the focus is on it. The screen ends above it there
  too. Your page can style `.er-message`.
- A sheet hides it or blocks its button, so close the sheet first.

So a message is never the only sign of what happened, or the only way to do something. For
what the user has to know, use an `Alert`.

## HTTP and storage

Start a request in `update`, and get the result as an event:

```rust,ignore
everyrust_ui::export_app!(Notes, start = Event::Started);

fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
    match event {
        // Sent once, before the first screen.
        Event::Started => Storage::get("notes").then_send(Event::Loaded),
        Event::RefreshPressed => Http::get("https://example.com/notes")
            .expect_json::<Vec<Note>>()
            .build()
            .then_send(Event::Received),
        // ...
    }
}
```

- **HTTP:** a 4xx or 5xx status is an `Err`. There are no cookies and no cache. A
  request stops after 60 seconds without data. On iOS and Android only `https` works,
  unless the app allows more in its `Info.plist` or its network security configuration.
- **Storage:** bytes under a key, private to the app. Operations run in the order in
  which you ask for them, and a crash never leaves half a value. The data is not
  encrypted by Everyrust and can be part of the device's backup, so
  **don't keep passwords or tokens in it**.
- **Secure storage:** `SecureStorage::set("token", bytes)`, `get` and `delete`, for small
  secrets. It is the Keychain on iOS, and AES-GCM with a key in the Keystore on Android. The
  values stay on the device, are in no backup, and are gone after a new installation. A
  browser has no such place, so there every result is `SecureStorageError::Unavailable`.

## Database

For data that the app searches, or that has to be there without a connection, there is SQLite:

```rust,ignore
const SHOP: Database = Database::new(
    "shop",
    // One statement each. Add new ones at the end, and never change one that users have.
    &["CREATE TABLE product (id TEXT PRIMARY KEY, name TEXT NOT NULL, stock INTEGER NOT NULL)"],
);

// `Found` gets a `Result<Vec<Product>, DatabaseError>`.
SHOP.query("SELECT * FROM product WHERE name = ? LIMIT 50", params![name]).then_send(Event::Found)

// All or nothing.
SHOP.transaction([
    Statement::new("INSERT INTO bill (id, product) VALUES (?, ?)", params![bill, product]),
    Statement::new("UPDATE product SET stock = stock - 1 WHERE id = ?", params![product]),
])
.then_send(Event::Sold)
```

- The platform does the work on another thread, in the order in which you ask for it.
- iOS uses the SQLite of the system. On Android it is a part of the app, about 0.6 MB of the
  download, because an older Android has an old one.
- Like storage, it is not encrypted by Everyrust.
- **Browsers have no database yet.** There every result is `DatabaseError::Unavailable`.
- Your tests can run the same SQL: see [`everyrust_db`](../everyrust_db). The example
  [`offline-shop`](../examples/offline-shop) does it.

## The app in the background

Ask for an event to know when the user leaves the app, and when they come back:

```rust,ignore
everyrust_ui::export_app!(Notes, start = Event::Started, phase = Event::PhaseChanged);

// In `update`:
Event::PhaseChanged(Phase::Background) => save(model),
Event::PhaseChanged(Phase::Foreground) => load_again(),
```

- `Background` means that nothing of the app is on screen: another app is open, the screen is
  locked, or in a browser another tab is in front. A system question above the app is not that.
- The platform can end the app then, without another event. Small work such as `Storage::set` has
  time. A request to a server can be cut off.
- Turning an Android phone is not a change.
- For work while the app is not on screen, such as sending what waits, the plugin
  [`everyrust_background`](../everyrust_background) asks the system for time, and the app gets the
  event `background` with a `BackgroundTime`. For it, the Rust code can start without a window.

## With and without a network

Ask for an event to know when the device loses its network, and when it has one again:

```rust,ignore
everyrust_ui::export_app!(Notes, start = Event::Started, online = Event::OnlineChanged);
```

- The event has a `bool`. Each app starts as if there is a network, and hears `false` at once if
  there is none.
- A network is not a server that answers, for example in a Wi-Fi with a page to sign in. So don't
  ask first: send the request, and handle its error.
- [`everyrust_sync`](../everyrust_sync) keeps what the user does without a network, and sends it
  later.

## Links

A link can open a screen of the app. [Links that open the app](../docs/links.md) says how.

## Plugins

A plugin adds native work or a native view that is not here, such as
[`everyrust_share`](../everyrust_share) for the share sheet and the clipboard. [Plugins](../docs/plugins.md)
says how to write one.

## Limits

- The SwiftUI renderer has been tried only on iOS, and the HTML one only in Chromium.
- In a browser, a list creates elements for all of its rows. There is no rendering on
  the server, so the page is empty without WebAssembly.
- `export_app!` supports apps that use `UiEffect`: UI updates, HTTP, storage, the clock,
  short messages and plugins. For other effects, use `UiRuntime` from your own Rust code.
- A request can't be cancelled on the native side, and a body has to fit in memory.
  Storage is for small values, and each value is written whole. Use a database for more.
- A database does not send anything to a server by itself.
- There is no secure storage in a browser, and none that asks for a fingerprint or a face.
- There is no custom drawing, and an animation can't be timed or stopped by the app.
- `view` builds the whole tree after each event.
- The [frame rate](../docs/frame-rate.md) was measured on one Android phone only.

## Changing the protocol

`tests/contract.rs` holds the JSON from Rust to the fixtures that the Swift and
Kotlin tests read. After a change on purpose, run it with `UPDATE_FIXTURES=1`, and
update the renderers until these pass:

```sh
swift test --package-path swift/EveryrustUI
cd examples/notes-native/android && ./gradlew :everyrust-ui:testDebugUnitTest
```

For the HTML renderer, run `cargo run -p notes_web` in `examples/notes-native`, and open
