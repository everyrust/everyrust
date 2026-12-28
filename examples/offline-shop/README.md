# Offline Shop

A shop for iOS and Android that works without a connection, made with Everyrust. It has 10,000
products that you can search, and a bill for everything that you sell. All of it is in a SQLite
database on the device.

- [`src/data.rs`](./src/data.rs): the tables, everything that the app asks them, and what the
  server gets
- [`src/lib.rs`](./src/lib.rs): what the app knows, what happens after each event, and the screens
- [`tests/shop.rs`](./tests/shop.rs): sells things in `cargo test`, with the same SQL in a real
  database
- [`server`](./server): a small server for the bills, to try it

Selling writes the bill, takes one from the stock and puts the bill into the outbox of
[`everyrust_sync`](../../everyrust_sync): all or nothing. If there is none left, a rule of the
table refuses it, and there is no bill either.

The bills go to the server when the app starts or comes back, when there is a network again, and
after each sale. While the app is closed, [`everyrust_background`](../../everyrust_background)
sends them about once an hour, when the system gives it time and there is a network. For this,
`AppMain.swift` and `ShopApplication.kt` let the plugin start the Rust app without a window, only
when that work runs. Then they show the number of the receipt. The server doesn't sell
"Himalaya red rice 1" any more, so it refuses that bill, and you can undo it.

A browser has no SQLite yet, so the web version only says that it can't keep the shop.

## Run

The server runs on this computer. The app also works without it, and then the bills wait:

```sh
cargo run -p shop_server
```

**iOS** needs Xcode and `xcodegen`. Then press Run in Xcode:

```sh
cd apple && xcodegen && open OfflineShop.xcodeproj
```

**Android** needs JDK 21, the Android SDK 36 and NDK 28.2.13676358. Start an emulator or connect a
phone, and then:

```sh
cd android && ./gradlew :app:installDebug
```

So that the phone or emulator finds the server of the computer:

```sh
adb reverse tcp:8787 tcp:8787
```
