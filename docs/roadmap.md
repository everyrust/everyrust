# What comes next

These five features are musts for real apps. Each one is done when it works on iOS, Android
and the web, and uses the platform's own control where there is one
([native first](../CLAUDE.md)). [All native libraries that apps need](#every-native-library-that-apps-need)
are below.

| | iOS | Android | Browser | State |
| --- | --- | --- | --- | --- |
| 1. Video player | AVKit | Media3, with Material 3 | `<video>` | Done |
| 2. Hot reload | The same for all | The same for all | The same for all | Done |
| 3. Camera and photos | The system camera, and the photo picker | The system camera, and the photo picker | A file field that opens the camera | Done: [`everyrust_photos`](../everyrust_photos) |
| 4. Animations | SwiftUI animations | Compose animations | CSS transitions | Done: [`Animated`](../everyrust_ui/README.md#animations) |
| 5. Maps | MapKit | Google Maps, with a key of the app | A link to Google Maps | Done: [`everyrust_maps`](../everyrust_maps) |

A photo in full screen, with zoom, comes with number 3. iOS has Quick Look for it. Material and
browsers have no control, so we look at the options first.

## The order

1. **Plugins (done):** an app can add its own native view and its own native call, in Swift and
   Kotlin, without a change to Everyrust ([how](plugins.md)). Each native feature is then a library
   of its own, and anybody can write one. The first is [`everyrust_share`](../everyrust_share):
   share, copy and paste, and opening a link.
2. **The life of the app and links into it (done):** the app knows when it
   [goes to the background](../everyrust_ui/README.md#the-app-in-the-background) and comes back,
   and a [link](links.md) opens the right screen. Not tried yet: the links of a website on iOS and
   Android, which need a website and a signed app.
3. **Photo picker and camera (done):** [`everyrust_photos`](../everyrust_photos). The camera brought
   the first permission.
4. **The other must-haves,** in this order: device information and haptics (done,
   [`everyrust_device`](../everyrust_device)), files (done,
   [`everyrust_files`](../everyrust_files)), notifications (done: those of the app
   itself, [`everyrust_notifications`](../everyrust_notifications), and those of a server,
   [`everyrust_push`](../everyrust_push), which nobody has tried yet with real accounts),
   sign-in with Apple, Google and passkeys (done, [`everyrust_sign_in`](../everyrust_sign_in);
   passkeys are tried in a browser, and the rest not yet, because it needs accounts and a website),
   and face or fingerprint (done, [`everyrust_unlock`](../everyrust_unlock); tried on a simulator, an
   emulator and in a browser, and not yet on a phone).

Everything under [Later](#later) comes after these. Maps are done,
[`everyrust_maps`](../everyrust_maps), and not tried yet on iOS and Android. The location of the
device is done, [`everyrust_location`](../everyrust_location), and not tried yet on a device. Work
in the background is done for iOS and Android, [`everyrust_background`](../everyrust_background),
and not tried yet on a device. Scanning a QR code or a barcode is done,
[`everyrust_scan`](../everyrust_scan), and not tried yet on a device. The live camera inside a
screen is done, [`everyrust_camera`](../everyrust_camera), and not tried yet on a device or in a
browser. Selling digital goods is done, [`everyrust_purchases`](../everyrust_purchases), and not
tried yet with the stores. Playing and recording sound is done,
[`everyrust_sound`](../everyrust_sound), and not tried yet on a device.
Animations don't depend on plugins, so they can come at any time.

## Hot reload

Done: [how it works, and its limits](../everyrust_cli/README.md#hot-reload). Not tried yet are a
real iPhone, and a change of a large app.

## Camera and photos

Done, as the plugin [`everyrust_photos`](../everyrust_photos): the app asks for a photo or a video
and gets the file, or nothing if the user closes the picker or the camera. Scanning a code is done
too, as the plugin [`everyrust_scan`](../everyrust_scan), with the scanner of each platform. A live
camera picture inside a screen is done too, as the plugin [`everyrust_camera`](../everyrust_camera).

## Animations

Done: the app says what changes and how, such as "fade" or "slide", and the platform draws each
frame ([how](../everyrust_ui/README.md#animations)). Rust doesn't send a message for each frame.
Free drawing, such as a chart, is a separate feature. Not tried yet on a real iPhone.

## Maps

Done, as the plugin [`everyrust_maps`](../everyrust_maps): a place with markers, and an event when
the user taps one.

- **iOS:** MapKit's `Map`, which needs no key.
- **Android:** Google Maps, with `maps-compose`. Each app brings its own key from Google, and the
  phone needs Google Play services.
- **Browser:** there is no map control, and we don't draw one. A link opens the place in Google
  Maps, so there is no map library and no server for maps.

Not there yet: the position of the user on the map, routes, groups of many markers, other
looks of the map, a camera that shows all the markers, and an event when the user moves the map.
The [README](../everyrust_maps/README.md#not-yet) lists them.

## Every native library that apps need

What common apps use, and what each platform has for it. "Add-on" means that it is not a part of
the framework, and only the apps that need it get it. This keeps other apps small, and their
privacy forms short.

### Have

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Calls to a server | URLSession | OkHttp | `fetch` |
| Small storage | A file of the app | A file of the app | IndexedDB |
| Secrets | Keychain | Keystore | None |
| Database | SQLite of the system | SQLite, in the app | None yet, needs SQLite in WebAssembly |
| Images | ImageIO | Coil | `<img>` |
| Video | AVKit | Media3 | `<video>` |
| Share (plugin) | Share sheet | Sharesheet | Web Share |
| Open a link, mail, phone or map app (plugin) | UIApplication | Intent | Link |
| Links that open the app | URL scheme, Universal Links | Intent filter, App Links | Address of the page |
| The app goes to the background and comes back | scenePhase | Lifecycle | Page Visibility |
| Online or not | NWPathMonitor | ConnectivityManager | `navigator.onLine` |
| Pick photos (plugin) | PHPickerViewController | Photo Picker | File field |
| Pick videos (plugin) | PHPickerViewController | Photo Picker | File field |
| Take a photo (plugin) | UIImagePickerController | Camera app | File field |
| Reminders that the app plans (plugin) | UserNotifications | AlarmManager, NotificationManager | None |
| Open and save files (plugin) | UIDocumentPickerViewController | Storage Access Framework | File field, download |
| Version, device, languages (plugin) | Bundle, UIDevice, Locale | PackageManager, Build, LocaleManager | `navigator` |
| Haptics (plugin) | UIFeedbackGenerator | HapticFeedbackConstants | Vibration API, not in Safari |
| Copy and paste text (plugin) | UIPasteboard, PasteButton | ClipboardManager | Clipboard API |
| Maps (plugin) | MapKit | Google Maps, needs a key and Google Play services | A link to Google Maps |
| Live camera inside a screen, and a photo from it (plugin) | AVFoundation | CameraX | `getUserMedia` |
| Scan a QR code or a barcode (plugin) | VisionKit, `DataScannerViewController` | Google's code scanner, needs Google Play services | File field and `BarcodeDetector`, only in Chromium |
| Where the device is (plugin) | Core Location | Fused Location, or LocationManager without Google Play services | Geolocation |
| Work in the background (plugin) | BackgroundTasks | WorkManager | None yet, needs the app in a service worker |
| Web page in the app, sign in with a browser (plugin) | WKWebView, ASWebAuthenticationSession | WebView, Auth Tab and Custom Tabs | `<iframe>`, redirect |
| Selling digital goods (plugin) | StoreKit | Play Billing | None, a payment service on the server |
| Play and record sound (plugin) | AVKit, AVAudioPlayer, AVAudioRecorder | Media3, MediaRecorder | `<audio>`, MediaRecorder |

### Must have

| | iOS | Android | Browser | Where |
| --- | --- | --- | --- | --- |
| Permissions | Each framework | Activity Result | Permissions API | Built in |
| Push notifications | APNs | Firebase Messaging | Web Push | Add-on |
| Face or fingerprint | LocalAuthentication | BiometricPrompt | WebAuthn | Add-on |
| Sign in, passkeys | AuthenticationServices | Credential Manager | WebAuthn | Add-on |

### Later

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Paying for real goods | Apple Pay | Google Pay | Payment Request |
| Ads | Google Mobile Ads | Google Mobile Ads | AdSense |
| Widgets on the home screen | WidgetKit | Glance | None |
| Contacts and calendar | Contacts, EventKit | Contacts and Calendar Provider | None that works everywhere |
| Bluetooth and NFC | Core Bluetooth, Core NFC | Bluetooth, NFC | Chrome only |
| Health data | HealthKit | Health Connect | None |
| Sensors | Core Motion | SensorManager | Device events |
| Charts | Swift Charts | None | None |
| Crash reports and statistics | MetricKit, or a service | Play Vitals, or a service | A service |
