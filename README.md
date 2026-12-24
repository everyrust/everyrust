# Everyrust

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/everyrust-logo-dark.svg">
  <img src="./docs/images/everyrust-logo.svg" height="96" alt="Everyrust">
</picture>

**Rust for every screen.**

Everyrust is an early-stage framework for building cross-platform apps in Rust.
The goal is to write both the app logic and the UI in Rust, and have the UI
rendered with each platform's own native components: SwiftUI on Apple platforms,
Jetpack Compose on Android, and HTML on the web.

> [!NOTE]
> The Rust UI layer is a prototype. It draws with SwiftUI, Jetpack
> Compose and HTML, and was tried on the iOS Simulator, the Android Emulator and in
> a Chromium browser. The rest of the repository is a renamed copy of [Crux](https://github.com/redbadger/crux)
> 0.20.0. Nothing is published to crates.io.

## Create an app

```sh
cargo install --path everyrust_cli
everyrust new my-app
```

The new folder has an app for iOS, Android and the web, and a README that says how to run
it on each.

## Crates

| Crate              | What it does                                                    |
| ------------------ | --------------------------------------------------------------- |
| `everyrust_core`   | Runtime, commands and effects, FFI bridge, type generation      |
| `everyrust_macros` | The `#[effect]` macro                                           |
| `everyrust_http`   | HTTP capability                                                 |
| `everyrust_kv`     | Key-value store capability                                      |
| `everyrust_time`   | Time capability                                                 |
| `everyrust_ui`     | UI in Rust, drawn with native components (prototype)            |
| `everyrust_web`    | Builds and serves an app for browsers                           |
| `everyrust_cli`    | The command `everyrust new`                                     |

## Build and test

```sh
cargo build --workspace
cargo test --workspace --all-features
```

The [examples](./examples) are separate workspaces. Their native shells need the
matching platform tools, such as Xcode or the Android SDK. The book is in
[docs/src](./docs/src).

## Credit and license

Everyrust is a fork of [Crux](https://github.com/redbadger/crux), created by
[Red Badger](https://red-badger.com/) and the Crux contributors. It is an
independent project, and is not affiliated with or endorsed by Red Badger.

Licensed under the [Apache License 2.0](./LICENSE). See [NOTICE](./NOTICE) for
the origin of the code and what was changed.
