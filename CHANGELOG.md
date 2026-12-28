# Changelog

## Unreleased

- `everyrust run` now uses an iPhone that is paired and connected, also if Xcode's list says
  Developer Mode is off, because that can be out of date. If it is really off, the install says
  how to turn it on. A real iPhone also comes before a simulator for `-d ios`.
- `everyrust run` now says why a phone is not ready also with `-d`, and whether it runs on a
  simulator, an emulator or a device. Before, `-d ios` took a simulator without a word when the
  iPhone was not ready.
- Added the plugin `everyrust_sound`, which plays and records sound. `SoundPlayer` is the player of
  the platform in a screen: AVKit's `AVPlayerViewController` on iOS, Media3's Material 3
  `MiniController` on Android, and `<audio controls>` in a browser. `PlaySound` plays a short
  sound without a player, along with the music of other apps, and quiet when the phone is silent.
  `RecordSound` and `StopRecording` record from the microphone into an M4A file with AAC, and in a
  browser into what it records, M4A or Opus in WebM or Ogg. The user is asked for the microphone
  the first time. In `tea-shop`, a gift card can have a recorded message.
- Added the plugin `everyrust_purchases`, to sell digital goods with the store of the platform:
  StoreKit 2 on iOS and Google Play Billing 9 on Android, with the system's sheet to pay. The app
  loads products with the price as the store writes it, buys one (purchased, pending or
  cancelled), finishes or consumes it, and reads what the user owns, also after "Restore
  purchases". Purchases that complete outside of the app, such as after Ask to Buy, come from
  `PurchaseUpdates`, which the app asks again after each answer. Each purchase has what a server
  needs to check it: the signed transaction of Apple, or the purchase token of Google Play. A
  browser has no store, and answers `PluginError::Unavailable`.
- Added the plugin `everyrust_camera`, a view with the live picture of the camera inside a screen:
  `AVCaptureVideoPreviewLayer` on iOS, CameraX with `CameraXViewfinder` on Android, and a `<video>`
  with `getUserMedia` in a browser. The app chooses the camera on the back or the front, and
  `Capture` takes a photo from it, as a JPEG file. The view asks for the camera when it appears,
  sends `Started`, `Denied` or `Unavailable`, and turns the camera off when it leaves the screen or
  the app goes to the background. It draws no buttons of its own.
- Added the plugin `everyrust_background`, for work while the app is not on screen: the app plans
  work with a name, an interval and conditions such as a network, and gets the event `background`
  of `export_app!` with `BackgroundTime::Started` when the system gives it time, with
  BackgroundTasks on iOS and WorkManager on Android, and `BackgroundTime::Ended` when that time is
  over. If the Rust code is not running, it starts then, without a window, and the app gets its
  `start` event and `Phase::Background` first. It says `FinishTask` when it is done. A failed run planned once is tried
  again on Android, and not on iOS. A browser can't do it yet. For it,
  `EveryrustApp.prepare(plugins:)` on iOS and `prepareEveryrust` on Android let a plugin start the
  Rust app without its UI, and `PluginRegistry.start` does it. In `offline-shop`, the bills are
  sent in the background.
- Added the plugin `everyrust_scan`, which scans a QR code or a barcode with the camera, in the
  scanner of the platform: VisionKit's `DataScannerViewController` on iOS, and Google's code scanner
  on Android, which needs no permission. A browser takes a photo with a file field and reads it
  with `BarcodeDetector`, where there is one. The app can ask for only some formats, such as QR
  codes. A code with only bytes in it, and no text, is an error on iOS and Android alike. In
  `tea-shop`, "Scan" opens the tea of a QR code.
- Added the plugin `everyrust_maps`, a map of a place with markers: MapKit on iOS, Google Maps on
  Android with a key of the app, and a link to Google Maps in a browser. In `tea-shop`, each tea
  shows where it grows.
- Added the plugin `everyrust_location`, which says where the device is, once for each time the
  app asks. The user can allow only an approximate location, and the app knows it. For a precise
  one, iOS and Android ask the user once more. Android asks to turn location on, and works without
  Google Play services.
- `everyrust_sync` brings what the other devices changed. A `Synced` table is on the server and on
  each device, and `Outbox::receive` gets its new, changed and removed rows. If two devices changed
  the same row, the newest change of each field wins, by the time on the device, and a removed row
  stays removed, also after a later edit. The server sends whole rows, and only it merges. `Report`
  has the new field `received`. The feature `testing` has `TestServer`, a server in memory, which
  also takes a merge of the app for a kind of rows.
- Added the plugin `everyrust_unlock`, to ask for the face, the finger or the screen lock of the user.
  In `tea-shop`, it can lock the past orders.
- Added the plugin `everyrust_web_view`: a web page inside a screen, with `WKWebView` on iOS,
  `WebView` on Android and an `<iframe>` in a browser, and sign-in on a website, such as with OAuth,
  in the browser of the platform: `ASWebAuthenticationSession` on iOS, and an Auth Tab or a Custom
  Tab on Android. The answer must have the `state` of the link. In a browser, a page of the app's
  own origin runs in the frame without that origin. It is not tried yet on a phone.
- Added `PickVideos` and `PickMedia` to the plugin `everyrust_photos`, which pick videos, or photos
  and videos together, with the picker of each platform. A video is a file, which `Video` plays.
  Its `size` and, on iOS and Android, its `path` help to send a large one a part at a time.
  In `tea-shop`, the card of a gift can have a video.
- Added `everyrust run`, which builds the app and opens it on a simulator, an emulator, a phone or in
  a browser, with hot reload, and `everyrust build` for `web`, `ios`, `ipa`, `apk` and `appbundle`.
- Added the commands `devices`, `emulators`, `install`, `logs`, `screenshot`, `symbolize`, `test`,
  `analyze`, `format`, `pub`, `clean`, `doctor`, `precache`, `upgrade`, `downgrade` and `completion`.
- Added `everyrust run --wifi`, which shows a code to scan with a phone in the same Wi-Fi: it opens
  the app with hot reload, or installs it on Android. `everyrust build apk --profile --qr` does the
  same for a build that doesn't need the computer. For the iOS part, an app that you already have
  needs `apple/debug-info.sh` and `postBuildScripts` in `apple/project.yml`, as in
  `examples/notes-native`.
- Hot reload works on an iPhone, through the Wi-Fi.
- Hot reload does nothing if a file changes that is not a part of the app.
- `everyrust_web` serves what users get with the argument `serve`.
- The web server for development takes the argument `--port`, such as
  `cargo run -p my_app_web -- --port 8081`, so that two apps can run at the same time, and
  `everyrust run --port 8081` uses it. It still uses port 8080 without it. If the port is taken, it
  says so before the build, and how to choose another. An argument that it doesn't know is now an
  error.
- Added `Animated` to `everyrust_ui`: content that comes, goes or changes with a `Transition`, which
  the platform draws. While `Animated::visible` shows nothing, it takes no space. On Android, it
  moves with the springs of Material 3. In `tea-shop`, the filter that is chosen fades in, and the stepper of the cart
  takes the place of "Add to cart".

## 0.0.1 - 2026-12-25

The first release. [RELEASE_NOTES.md](./RELEASE_NOTES.md) has the short version.

- Added `install.sh`, which installs the command `everyrust` on macOS and Linux without a clone of
  this repository.
- `everyrust new` puts a copy of Everyrust into the folder `.everyrust` of the app. With `--path`,
  an app uses a clone, as before. The new `everyrust update` replaces the copy with the version of
  the command.
- Added `everyrust_ui`, a UI tree in Rust with diffing, and the Swift package
  `EveryrustUI`, which draws it with SwiftUI.
- Added the Android library `everyrust-ui`, which draws the same tree with Jetpack
  Compose and Material 3. `examples/notes-native` runs on both platforms.
- Added HTTP and storage to `everyrust_ui`. `UiEffect` has the new variants `Http`
  and `Storage`, and `export_app!` takes an event to send when the app starts.
- Added a renderer for browsers to `everyrust_ui`, in Rust. `examples/notes-native` also
  runs in a browser.
- Added `gap`, `align` and `fill` to the layout of `everyrust_ui`.
- Added `SecureStorage` to `everyrust_ui`, for secrets such as a token: the Keychain on iOS, and
  the Keystore on Android. `UiEffect` has the new variant `SecureStorage`. In a browser, it gives
  an error.
- `everyrust new` makes one `src` folder with `core`, a folder for each feature, and `tests`. A
  build is for debug, profile or production, each with its own file in `env`.
- New apps have the icon of Everyrust on each platform, until you replace it.
- Added `Width` to `everyrust_ui`, so that an app can use the room of a wide window.
- Added `Message` to `everyrust_ui`, a short text that goes away, with a button such as "Undo":
  Material's snackbar on Android, the bar above the tabs from iOS 26.1, and a popover in a
  browser. `UiEffect` has the new variant `Message`. In `tea-shop`, "Order again" shows one
  and no longer opens the cart, and a tea that was removed from the cart can come back.
- Added `Video` to `everyrust_ui`, in the platform's own player.
- Added `Database` to `everyrust_ui`, from the new crate `everyrust_db`: SQLite on iOS and Android,
  with migrations, transactions, and rows as your own types. `UiEffect` has the new variant
  `Database`. In a browser, it gives an error. `examples/offline-shop` sells 10,000 products
  without a connection.
- Added plugins to `everyrust_ui`: a library can add native work and native views in Swift and
  Kotlin, and an app lists them in `EveryrustApp(plugins:)`. `UiEffect` has the new variant
  `Plugin`. The first one is `everyrust_share`, to share, copy, paste and open links.
- Added the plugin `everyrust_sign_in`, to sign in with Apple, Google or a passkey on the platform's own
  screens. Apple, Google, and passkeys on phones are not tried yet with real accounts.
- Fixed the style for icons in a browser, which also changed the pictures in the view of a plugin.
- Added the plugin `everyrust_push`, for notifications from a server, with the services of Apple and
  Google. It is not tried yet with real accounts. For plugins of your own, `everyrust_notifications`
  now has `allowNotifications` in Swift and Kotlin, and `showNotification` in Kotlin.
- Added the plugin `everyrust_notifications`, for reminders that the app plans. The platform shows
  them also when the app is closed, and a tap can open a link of the app. In Swift, a plugin can
  give the app such a link with `PluginRegistry.open`.
- Fixed links on Android after the system ended the app: the app opened the link from before, and
  not the new one.
- Added the plugin `everyrust_files`, to open and save files with the screens of each platform. It
  needs no permission. For plugins of your own, there are `plugin::Bytes` in Rust and `askActivity`
  in Kotlin.
- Added the plugin `everyrust_device`: the version of the app, its device and languages, and
  haptics. New apps have a version on iOS; in an app that you already have, add `MARKETING_VERSION`
  and `CURRENT_PROJECT_VERSION` to `apple/project.yml`.
- Added `TakePhoto` to the plugin `everyrust_photos`, which opens the camera of the platform,
  `OpenSettings` to `everyrust_share`, and `PluginError::Denied` for what the user did not allow.
- Added `everyrust_sync`, which sends what the user did without a connection: jobs in the database
  of the app, one after the other, each with an `Idempotency-Key`. `examples/offline-shop` sends
  its bills with it.
- An app can know when the device loses its network and has one again: `export_app!` takes
  `online`. Android apps get the permission `ACCESS_NETWORK_STATE` for it, which asks the user
  nothing.
- Added the plugin `everyrust_photos`, to pick photos with the picker of each platform. It needs no
  permission. On iOS, `Image` can now also show a file of the app.
- On iOS, buttons in a row between the fields of a form have their own color again.
- An app can know when the user leaves it and comes back, and which link opened it:
  `export_app!` takes `phase` and `link`. For links, an app that you already have needs
  `android:launchMode="singleTask"` in its Android manifest, and `<base href="/">` in its page.
- Added hot reload. `everyrust dev` gives the open app on iOS and Android the new Rust code after
  each change, and `cargo run -p <app>_web` does it for the open page. The app stays where it was.
- On Android, an app now asks for the fastest rate of the screen, such as 120 Hz. Some phones
  drew it at 60 Hz before.
- Animations can run at 120 Hz on iPhones that can. New apps have the key for it in
  `apple/App/Info.plist`; add it to an app that you already have.
- On Android, `headline` text no longer looks like `body` text, and the search bar of a phone
  that is held sideways is below the title.
- On Android, the actions of a list row are in Material's menu at the end of the row, tabs are
  at the side of a wide window, and every button of an alert is a text button.
- On iOS, a column with fields, menus, switches or pickers is now a `Form`, so that they line
  up in rows. Text suggestions are rows below their field there. They no longer stay away
  when SwiftUI reports the same text twice.
- Added `DateRangePicker` to `everyrust_ui`, for a first and a last day: Material's calendar
  for a range on Android, and two date pickers on iOS and in a browser.
- On iOS, a `Checkbox` of `everyrust_ui` is now the switch of the platform, which has no
  checkbox.
- Added `DatePicker`, `TimePicker`, `Text::date` and `Text::time` to `everyrust_ui`, with the
  types `Date` and `Time`, and `Clock::now` for the date and time where the user is.
  `UiEffect` has the new variant `Clock`. The example `tea-shop` asks for a delivery day.
- Added `Tabs::badge` for a number on a tab, and the icons `Cart` and `Filter`, to
  `everyrust_ui`. In JSON, a tab now has `badge`.
- Added `Stepper` to `everyrust_ui`, for a small number with buttons: `Stepper` on iOS, icon
  buttons on Android and a number field in a browser.
- Added `Accordion` to `everyrust_ui`: `DisclosureGroup` on iOS, list items on Android and
  `<details>` in a browser. It replaces the one from `everyrust add`.
- Added `Screen::search` to `everyrust_ui`, for the search bar of the platform.
- Added `MultiSelect`, `List::action` for buttons behind a row, `TextField::suggestions` for
  a list that floats below a field, and the icon `Star` to `everyrust_ui`. In JSON, a list
  now has `actions` and a text field has `suggestions`.
- The example `tea-shop` uses the new widgets, and can filter teas and repeat an order.
- Added the command `everyrust add`, which copies a widget into the `ui` folder of an app:
  `autocomplete` or `bento`.
- Added `Grid::wide`, for a child that takes several columns, and the icons `Expand` and
  `Collapse`.
- Added `Select`, `Checkbox`, `Card` and `Grid` to `everyrust_ui`.
- Added `TextField::kind`, `TextField::error` and `Button::disabled` to `everyrust_ui`. On
  iOS, the label of a field stays when it has text.
- Added the example `tea-shop`. On iOS, text buttons are now large enough for a finger,
  buttons in a sheet follow the theme, and what is around a list has its background.
- Added `Image`, `Toggle` and `Alert` to `everyrust_ui`, and `Screen::sheet` and
  `Screen::alert`.
- Added `Theme` to `everyrust_ui`: an accent colour and the corners of buttons, with
  exceptions for a platform. `export_app!` now has names for its settings.
- Added the command `everyrust new`, which creates an app for iOS, Android and the web, and
  `everyrust_web`, which builds and serves an app for browsers.
- Forked from [Crux](https://github.com/redbadger/crux) `crux_core-v0.20.0` and
  renamed to Everyrust. Crate versions are unchanged from that release. The
  earlier history is in [docs/upstream](./docs/upstream).
