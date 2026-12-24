# Tea Shop

A small shop for iOS, Android and the web, made with Everyrust: teas with pictures and a
search, a cart that is kept on the device, an order form, and past orders. It is an
example, so an order is only saved on the device. Nothing is sent or paid.

It started with `everyrust new`, and has no code for a single platform. The whole app is
in [`shared/src`](./shared/src):

- `lib.rs`: what the app knows, and what happens after each event
- `shop.rs`: teas, prices, the cart and orders, without any UI
- `theme.rs`: the colour and shape of all buttons, with exceptions for a platform
- `ui`: the app's own widgets, such as `app_button`
- `screens`: one file for each screen, made of those widgets

## Run

**Web**, at `http://localhost:8080`:

```sh
cargo run -p tea_shop_web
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

## Test

```sh
cargo test
```

## What Everyrust is missing

We made this app to find out. The most important is first.

1. **A form can't guide people.** A field can't show a problem, choose a keyboard (email,
   phone, number), fill in a name or address, or start with the focus. A button can't be
   disabled. On iOS, a field loses its label when it has text.
2. **No date or time.** An app can't ask for today's date, so orders have only a number.
3. **Few icons.** There are seven, and none for a cart, so the cart has a plus.
4. **No button with only an icon,** outside a toolbar. "−" and "+" are texts, and a screen
   reader can't say "One more".
5. **No badge on a tab.** The count is in its title: "Cart (2)".
6. **No chosen row.** Next to an open tea, the list doesn't show which one it is.
7. **No format for money and dates** of the user's country, and no translations.
8. **No short message** that goes away, such as "Added to cart".
9. **The web server for development always uses port 8080,** so two apps can't run at the
   same time.

Real orders also need payment, sign-in and secure storage.

## Good to know

- There is no app icon or release signing.
- The pictures were drawn for this example.
