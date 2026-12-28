<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./docs/images/everyrust-logo-dark.svg">
    <img src="./docs/images/everyrust-logo.svg" width="480" alt="Everyrust">
  </picture>
</h1>

<p align="center"><strong>Rust for every screen.</strong></p>

<p align="center">
  <a href="https://github.com/everyrust/everyrust/actions/workflows/build.yaml"><img src="https://github.com/everyrust/everyrust/actions/workflows/build.yaml/badge.svg?branch=main" alt="Build"></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="#create-an-app">Create an app</a> ·
  <a href="#widgets">Widgets</a> ·
  <a href="./docs/architecture.md">How it works</a> ·
  <a href="#examples">Examples</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="./docs/images/everyrust-demo.svg" width="100%" alt="A crab sits on Rust code for a page of a tea shop. The same app appears with SwiftUI on iOS, Jetpack Compose on Android and HTML on the web. A tea is opened and added to the cart on all three.">
</p>

Everyrust is a framework for building iOS, Android and web apps in Rust. You write the
logic and the UI once, and each platform draws it with its own native components:
SwiftUI on iOS, Jetpack Compose on Android, and HTML on the web.

**Heavy work is where Rust helps.** On an Android phone, Rust sorted 500,000 sales in 0.26 seconds
and Dart in 1.1, and Rust read a large JSON answer 4 to 5 times faster. Other jobs were closer, and
scrolling is about as fast as in Flutter. [All results, and what they don't
show](./docs/comparison.md#speed).

> [!NOTE]
> Everyrust is at an early stage, and the UI layer is a prototype. It was tried on the
> iOS Simulator, the Android Emulator and in a Chromium browser. Nothing is published to
> crates.io.

```rust
use everyrust_core::{App, Command, render::render};
use everyrust_ui::prelude::*;

everyrust_ui::export_app!(Counter);

#[derive(Default)]
pub struct Counter;

#[derive(Clone, Debug)]
pub enum Event {
    AddPressed,
}

impl App for Counter {
    type Event = Event;
    type Model = u32;
    type ViewModel = Node<Event>;
    type Effect = UiEffect;

    /// Changes the model after an event.
    fn update(&self, event: Event, count: &mut u32) -> Command<UiEffect, Event> {
        match event {
            Event::AddPressed => *count += 1,
        }
        render()
    }

    /// Describes the screen.
    fn view(&self, count: &u32) -> Node<Event> {
        let content = Column::new()
            .child(Text::new(format!("Count: {count}")).title())
            .child(Button::new("Add", Event::AddPressed).primary());
        Screen::new("Counter", content).into()
    }
}
```

## Create an app

You need [Rust](https://rustup.rs). iOS also needs Xcode and `xcodegen`, and Android
needs JDK 21, the Android SDK and the NDK.

```sh
curl -fsSL https://raw.githubusercontent.com/everyrust/everyrust/main/install.sh | sh
everyrust new my-app
cd my-app
everyrust run
```

This opens the app on the simulator, emulator or phone that is running, or in your browser.
`everyrust doctor` says what is missing for a platform. [`install.sh`](./install.sh) works on macOS and Linux, and needs no `sudo`. The app has
its own copy of Everyrust, and `everyrust update` replaces it with a newer one.

### Run and build

> [!NOTE]
> `everyrust run` and the other commands here are not in a release yet. Until they are, install them
> with `cargo install --git https://github.com/everyrust/everyrust everyrust_cli`.

```sh
everyrust devices              # where the app can run
everyrust run                  # on the device that is running, or it asks
everyrust run -d ios           # starts a simulator if none is running. Or: android, web, a name
everyrust run --wifi           # shows a code to scan with a phone, without a cable
everyrust run --profile        # as fast as for users

everyrust build web            # a folder for any web server
everyrust build ipa            # for the App Store
everyrust build appbundle      # for Google Play
everyrust build apk --profile --qr   # scan the code to install it on an Android phone
```

There are also `test`, `analyze`, `format`, `install`, `logs`, `screenshot`, `clean` and more.
[All commands, signing, and the same commands in Flutter](./everyrust_cli/README.md#run-and-build).

### Hot reload

While `everyrust run` is open, change the code and save. The open app has the new code in a few
seconds, with the same screen open and the same text in the fields. If you start the app from Xcode
or Android Studio, `everyrust dev` does only this part.

[How it works, and its limits](./everyrust_cli/README.md#hot-reload).

## Widgets

The [UI guide](./everyrust_ui/README.md) lists the widgets, and explains layout, themes,
HTTP, storage and the current limits.

### Make your own

A widget of your app is a function that puts others together. It needs no Swift, Kotlin
or HTML, and works on every platform:

```rust
fn price_row(name: &str, price: &str, event: Event) -> Row<Event> {
    Row::new()
        .child(Text::new(name).headline().fill())
        .child(Text::new(price).caption())
        .child(Button::new("Add", event))
}
```

Use it like any other: `Column::new().child(price_row("Mint tea", "$3", Event::AddPressed))`.

### Add one to Everyrust

If the platforms have a native control that Everyrust lacks, add it to the framework. A
widget is a description in Rust, and a few lines in each of the three renderers.
[Add a widget](./CONTRIBUTING.md#add-a-widget) goes through every file, with an example.

## When to use it for the web

Everyrust is for apps first. On the web, your Rust runs as WebAssembly and creates real
HTML elements, so one codebase gives you a web version of your mobile app.

| You are building                                         | Use                                                  |
| -------------------------------------------------------- | ---------------------------------------------------- |
| A mobile app that also runs in the browser               | Everyrust                                            |
| A dashboard or a tool that people open to work in        | Everyrust                                            |
| A public site, such as a landing page, a blog or a shop  | A web framework, with your logic in Rust if you like |

A public site needs things that Everyrust doesn't have yet. The page is empty until the
WebAssembly is loaded, because nothing is rendered on a server. Screens have no addresses of
their own, so nobody can link to one. The other [limits](./everyrust_ui/README.md#limits) are
in the UI guide.

You can still share the logic: [`counter/web-nextjs`](./examples/counter/web-nextjs) and
[`weather/web-nextjs`](./examples/weather/web-nextjs) have a UI in Next.js on top of a Rust
core.

## Compared with React Native and Flutter

They are mature, and Everyrust is a prototype. Its difference is that you write only Rust, and
people get the platform's own interface. See [the comparison](./docs/comparison.md), with
measurements of all three on one phone. [What comes next](./docs/roadmap.md) lists the features
that we build now.

## How it works

<p align="center">
  <img src="./docs/images/architecture-tap.svg" width="100%" alt="A tap on a native button goes to Rust as an event. Rust finds the handler, runs update and view, and compares the trees. One patch goes back, and one native text changes.">
</p>

Your `view` says what a screen means, such as a title or a primary button. Everyrust
compares it with the last one, and sends only the changes to the renderer of the platform.

[How Everyrust works](./docs/architecture.md) explains the tree, the bridge and the native side.

| Folder                                         | What it is                                                 |
| ---------------------------------------------- | ---------------------------------------------------------- |
| [`everyrust_ui`](./everyrust_ui)               | UI in Rust, and the renderer for browsers (prototype)      |
| [`swift/EveryrustUI`](./swift/EveryrustUI)     | The SwiftUI renderer                                       |
| [`android/everyrust-ui`](./android/everyrust-ui) | The Jetpack Compose renderer                             |
| [`everyrust_share`](./everyrust_share)         | Share, copy, paste and open links ([a plugin](./docs/plugins.md)) |
| [`everyrust_photos`](./everyrust_photos)       | Pick photos and videos, and take photos (a plugin)         |
| [`everyrust_device`](./everyrust_device)       | Version, device, languages and haptics (a plugin)          |
| [`everyrust_files`](./everyrust_files)         | Open and save files (a plugin)                             |
| [`everyrust_notifications`](./everyrust_notifications) | Reminders that the app plans (a plugin)            |
| [`everyrust_push`](./everyrust_push)           | Push notifications (a plugin)                              |
| [`everyrust_sign_in`](./everyrust_sign_in)     | Sign in with Apple, Google and passkeys (a plugin)         |
| [`everyrust_unlock`](./everyrust_unlock)       | Unlock with a face, a finger or the screen lock (a plugin) |
| [`everyrust_maps`](./everyrust_maps)           | A map of a place, with markers (a plugin)                  |
| [`everyrust_location`](./everyrust_location)   | Where the device is (a plugin)                             |
| [`everyrust_background`](./everyrust_background) | Work while the app is not on screen (a plugin)           |
| [`everyrust_scan`](./everyrust_scan)           | Scan a QR code or a barcode with the camera (a plugin)     |
| [`everyrust_sound`](./everyrust_sound)         | Play and record sound (a plugin)                           |
| [`everyrust_purchases`](./everyrust_purchases) | Sell digital goods with the App Store and Google Play (a plugin) |
| [`everyrust_camera`](./everyrust_camera)       | The live camera inside a screen, and a photo from it (a plugin) |
| [`everyrust_web_view`](./everyrust_web_view)   | A web page in the app, and sign-in with a browser (a plugin) |
| [`everyrust_core`](./everyrust_core)           | Runtime, commands and effects, FFI bridge, type generation |
| [`everyrust_macros`](./everyrust_macros)       | The `#[effect]` macro                                      |
| [`everyrust_http`](./everyrust_http)           | HTTP capability                                            |
| [`everyrust_kv`](./everyrust_kv)               | Key-value store capability                                 |
| [`everyrust_db`](./everyrust_db)               | SQLite database capability                                 |
| [`everyrust_sync`](./everyrust_sync)           | Sends what was done without a connection, and gets what others changed |
| [`everyrust_time`](./everyrust_time)           | Time capability                                            |
| [`everyrust_web`](./everyrust_web)             | Builds and serves an app for browsers                      |
| [`everyrust_cli`](./everyrust_cli)             | The command `everyrust`, with `new`, `add`, `dev` and `update` |
| [`everyrust_dev`](./everyrust_dev)             | Hot reload, for the two above                              |

## Examples

With the UI in Rust:

- [`tea-shop`](./examples/tea-shop): a small shop with a cart, an order form and a theme
- [`push`](./examples/push): push notifications, on iOS and Android
- [`sign-in`](./examples/sign-in): Apple, Google, passkeys and a browser, and a web page in the app
- [`notes-native`](./examples/notes-native): notes kept on the device, and a tab to try the widgets
- [`offline-shop`](./examples/offline-shop): 10,000 products and their bills in a database on the device, sent when there is a connection

With the logic in Rust and a UI written for each platform, as in Crux:
[`counter`](./examples/counter), [`counter-http`](./examples/counter-http),
[`counter-middleware`](./examples/counter-middleware),
[`counter-routing`](./examples/counter-routing), [`notes`](./examples/notes) and
[`weather`](./examples/weather). The book in [docs/src](./docs/src) is about this way.

## Contributing

Bug reports, ideas, docs and code are welcome. [CONTRIBUTING.md](./CONTRIBUTING.md) says
how to set up, test and send a change. Some places to start:

- Add a [widget](./CONTRIBUTING.md#add-a-widget) or an [icon](./CONTRIBUTING.md#add-an-icon).
- Pick something from [what the tea shop is missing](./examples/tea-shop/README.md#what-everyrust-is-missing).
- Try an app on a real device or in another browser, and
  [open an issue](https://github.com/everyrust/everyrust/issues) about what breaks.

Please follow the [code of conduct](./CODE_OF_CONDUCT.md).

## Credit and license

Everyrust is a fork of [Crux](https://github.com/redbadger/crux), created by
[Red Badger](https://red-badger.com/) and the Crux contributors. It is an
independent project, and is not affiliated with or endorsed by Red Badger.

Licensed under the [Apache License 2.0](./LICENSE). See [NOTICE](./NOTICE) for
the origin of the code and what was changed.
