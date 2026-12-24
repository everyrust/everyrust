# Links that open the app

A link can open one screen of an app. The app gets it as an event, on every platform the same:

```rust,ignore
everyrust_ui::export_app!(Shop, start = Event::Started, link = Event::LinkOpened);

// In `update`:
Event::LinkOpened(link) => match link.path()[..] {
    ["teas", id] => model.open = Some(id.to_owned()),
    ["cart"] => model.tab = CART,
    _ => return Message::new("We don't have what this link is for").show(),
},
```

- `teashop://teas/mint` and `https://tea.example.com/teas/mint` have the same path.
- `link.query("from")` is a value after the `?`.
- If the link starts the app, the event comes right after the `start` event. What `start` loads
  is not there yet.
- Close what is above the screen, such as a sheet. `open` in
  [`examples/tea-shop`](../examples/tea-shop/shared/src/lib.rs) does this.

**Anybody can make a link.** Open a screen with it, but don't buy, send or delete something
without asking the user.

## A scheme of the app

The links look like `teashop://teas/mint`. They work without a website, but only if the app is
installed, and another app can use the same scheme. So don't put a secret in them.

**iOS,** in `Info.plist`:

```xml
<key>CFBundleURLTypes</key>
<array>
    <dict>
        <key>CFBundleURLName</key>
        <string>com.example.teashop</string>
        <key>CFBundleURLSchemes</key>
        <array>
            <string>teashop</string>
        </array>
    </dict>
</array>
```

**Android,** in the `<activity>` of `AndroidManifest.xml`:

```xml
<intent-filter>
    <action android:name="android.intent.action.VIEW" />
    <category android:name="android.intent.category.DEFAULT" />
    <category android:name="android.intent.category.BROWSABLE" />
    <data android:scheme="teashop" />
</intent-filter>
```

The activity also needs `android:launchMode="singleTask"`, so that a link doesn't open the app a
second time. New apps have it.

## The links of your website

The links look like `https://tea.example.com/teas/mint`, and open the website if the app is not
installed. Your website has to say that the app belongs to it. We have not tried this yet, because
it needs a website and a signed app.

- **iOS:** add the capability "Associated Domains" with `applinks:tea.example.com`, and
  [put a file on the website](https://developer.apple.com/documentation/xcode/supporting-associated-domains).
- **Android:** add an intent filter like the one above, with `android:autoVerify="true"` and
  `<data android:scheme="https" android:host="tea.example.com" />`, and
  [put a file on the website](https://developer.android.com/training/app-links/verify-android-applinks).

## In a browser

The address of the page is the link, and nothing has to be set up in the app.

- The server has to answer an address such as `/teas/mint` with `index.html`. The one for
  development does.
- `index.html` needs `<base href="/">`, or the folder of the app if it is not at the start of the
  website. New apps have it. The path in the event is without that folder.
- If the link opens a screen of a `Navigation`, the back button leads to the start of the app.
  Otherwise the address stays until the page is closed.
- The address does not change when the user goes to a screen in the app.

## Try it

```sh
xcrun simctl openurl booted teashop://teas/mint
adb shell am start -a android.intent.action.VIEW -d teashop://teas/mint
```
