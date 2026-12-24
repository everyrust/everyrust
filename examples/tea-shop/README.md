# Tea Shop

A small shop for iOS, Android and the web, made with Everyrust: teas with pictures, a
search and a filter, a cart that is kept on the device, an order form, and past orders that
can be ordered again. It is an example, so an order is only saved on the device. Nothing is sent or paid.

It started with `everyrust new`, and has no code for a single platform. The whole app is
in [`shared/src`](./shared/src):

- `lib.rs`: what the app knows, and what happens after each event
- `shop.rs`: teas, prices, the cart and orders, without any UI
- `theme.rs`: the colour and shape of all buttons, with exceptions for a platform
- `ui`: the app's own widgets, such as `app_button`. The accordion, the autocomplete and the
  bento grid come from `everyrust add`, without changes.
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

We made this app to find out, and rebuilt it when there were more widgets. The most
important is first.

1. **No search bar.** Search is a normal text field with a label above it. The platforms
   have a better one, with an icon, a button to clear it, and a place in the title bar.
2. **No date or time.** An app can't ask for today's date, so orders have only a number.
3. **No short message** that goes away. "Order again" has to open the cart to show that it
   did something.
4. **Few icons.** There is none for a cart or a filter, so these have a plus and a gear.
5. **No button with only an icon,** outside a toolbar. "−" and "+" are texts, and a screen
   reader can't say "One more".
6. **A card that can be pressed looks like any other,** and it can't have a button in it,
   such as "Add to cart" below each tea.
7. **An empty menu for several choices says nothing.** "Kinds" should say "All".
8. **On iOS, a menu has its label next to it, and a field above it.** They don't line up in
   one row, so the filter is in a sheet on a tablet too.
9. **All rows of a list have the same buttons.** "Order again" is also on orders that are
   too old for it, which then say so.
10. **No badge on a tab.** The count is in its title: "Cart (2)".
11. **No format for money and dates** of the user's country, and no translations.
12. **The web server for development always uses port 8080,** so two apps can't run at the
    same time.
13. **A field can't take the focus** from the app, and the return key doesn't go to the
    next field. There is no field for passwords.

Real orders also need payment, sign-in and secure storage.

## Good to know

- There is no app icon or release signing.
- The pictures were drawn for this example.
