# Tea Shop

A small shop for iOS, Android and the web, made with Everyrust: teas with pictures, a
search and a filter, a cart that is kept on the device, an order form with a delivery day, and past orders that
can be ordered again. It is an example, so an order is only saved on the device. Nothing is sent or paid.

It started with `everyrust new`, and has no code for a single platform. The whole app is
in [`shared/src`](./shared/src):

- `lib.rs`: what the app knows, and what happens after each event
- `shop.rs`: teas, prices, the cart and orders, without any UI
- `theme.rs`: the colour and shape of all buttons, with exceptions for a platform
- `ui`: the app's own widgets, such as `app_button`. The autocomplete and the bento
  grid come from `everyrust add`, without changes.
- `screens`: one file for each screen, made of those widgets

## Run

**Web**, at `http://localhost:8080`:

```sh
cargo run -p tea_shop_web
```

If another app already uses port 8080, choose another port:

```sh
cargo run -p tea_shop_web -- --port 8081
```

**iOS** needs Xcode and `xcodegen`. Then press Run in Xcode:

```sh
cd apple && xcodegen && open TeaShop.xcodeproj
```

**Android** needs JDK 21, the Android SDK 36 and NDK 28.2.13676358. Start an emulator or
connect a phone, and then:

```sh
cd android && ./gradlew :app:installDebug
```

The map of where a tea grows needs a key for Google Maps. Without one, the map stays empty.
[How to get it](../../everyrust_maps/README.md#add-it-to-an-app), and then:

```sh
cd android && ./gradlew -PMAPS_API_KEY=your-key :app:installDebug
```

Links such as `teashop://teas/mint`, `teashop://cart` and `teashop://orders` open a screen, and in
a browser `http://localhost:8080/teas/mint`. [How this works](../../docs/links.md).
"Scan" on the list of teas reads a QR code with such a link, with
[`everyrust_scan`](../../everyrust_scan).
A gift card can have a message that the user records and listens to, with
[`everyrust_sound`](../../everyrust_sound).

## Test

```sh
cargo test
```

## What Everyrust is missing

We made this app to find out, and rebuilt it when there were more widgets. The most
important is first.

1. **A short message can't be seen everywhere.** Before iOS 26.1, only the number on the
   cart shows that "Order again" did something, and there is no "Undo" for a removed tea.
2. **Few icons,** and an app can't bring its own.
3. **No button with only an icon,** outside a toolbar, such as a star next to the name of
   a tea.
4. **A card that can be pressed looks like any other,** and it can't have a button in it,
   such as "Add to cart" below each tea.
5. **An empty menu for several choices says nothing.** "Kinds" should say "All".
6. **On iOS, controls only line up below each other,** in a form. In one `Row`, a menu has
   its label next to it, and a field above it, so the filter is in a sheet on a tablet too.
7. **All rows of a list have the same buttons.** "Order again" is also on orders that are
   too old for it, which then say so.
8. **No format for money** of the user's country, no date inside a sentence, and no
   translations.
9. **A field can't take the focus** from the app, and the return key doesn't go to the
   next field. There is no field for passwords.

Real orders also need payment, sign-in and secure storage.

## Good to know

- There is no app icon or release signing.
- The pictures were drawn for this example.
