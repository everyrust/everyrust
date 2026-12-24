# Offline Shop

A shop for iOS and Android that works without a connection, made with Everyrust. It has 10,000
products that you can search, and a bill for everything that you sell. All of it is in a SQLite
database on the device.

- [`src/data.rs`](./src/data.rs): the tables, and everything that the app asks them
- [`src/lib.rs`](./src/lib.rs): what the app knows, what happens after each event, and the screens
- [`tests/shop.rs`](./tests/shop.rs): sells things in `cargo test`, with the same SQL in a real
  database

Selling writes the bill and takes one from the stock, both or none. If there is none left, a rule
of the table refuses it, and there is no bill either.

**Nothing is sent.** Each bill says that it waits for a connection, and has an id with which a
server could tell that it has the bill already. Sending them is up to the app for now.

A browser has no SQLite, so the web version only says that it can't keep the shop.

## Run

**iOS** needs Xcode and `xcodegen`. Then press Run in Xcode:

```sh
cd apple && xcodegen && open OfflineShop.xcodeproj
```

**Android** needs JDK 21, the Android SDK 36 and NDK 28.2.13676358. Start an emulator or connect a
phone, and then:

```sh
cd android && ./gradlew :app:installDebug
```
