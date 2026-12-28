# Everyrust Scan

A plugin that scans a QR code or a barcode with the camera, in the scanner of each platform:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Uses | VisionKit, `DataScannerViewController` | Google's code scanner, of Google Play services | A file field with `capture`, and `BarcodeDetector` |
| What the user sees | The live camera above the app, with Cancel | The live camera of Google's scanner, with its own buttons | The camera app of a phone, or a file chooser on a computer |
| Asks the user | For the camera, the first time | Nothing: the scanner is not a part of the app | Nothing |
| `PluginError::Unavailable` | An iPhone older than the XS, an iPad without an A12 chip, or the Simulator | No Google Play services | No `BarcodeDetector`: Safari, Firefox, and Chromium on Windows and Linux |

```rust,ignore
use everyrust_scan::{Format, ScanCode};

// In `update`, when the user presses the button for it:
Event::ScanPressed => return ScanCode::new().request().then_send(Event::Scanned),
// Only QR codes:
Event::ScanPressed => return ScanCode::only([Format::Qr]).request().then_send(Event::Scanned),

// And when it is there:
Event::Scanned(Ok(Some(code))) => model.ticket = Some(code.text().to_owned()),
Event::Scanned(Ok(None)) => {} // The user closed the scanner.
Event::Scanned(Err(PluginError::Denied)) => { /* Say how to allow the camera in the settings. */ }
Event::Scanned(Err(PluginError::Unavailable)) => { /* Let the user type the code. */ }
```

- **One code:** the scanner closes by itself when it finds a code, and the answer is that code. The
  user doesn't need to press anything. If the camera sees several, it is one of them.
- **Closed:** the answer is `None` if the user closes the scanner.
- **Formats:** `ScanCode::new()` finds all the formats of `Format` that every platform can read: QR, Aztec,
  Data Matrix, PDF417, EAN-13, EAN-8, UPC-E, Code 128, Code 39, Code 93, Codabar and ITF. With
  `ScanCode::only`, it finds only those, and doesn't see the others.
- **UPC-A is EAN-13:** iOS reads a UPC-A code as an EAN-13 code with a 0 first, so Android and
  browsers give it so too. The text has 13 digits on every platform.
- **Text:** `code.text()` is what the code says. If the scanner finds a code with only bytes in it,
  and no text, the answer is `PluginError::Failed`, which says so.
- **Anybody can print a code,** so treat its text like text that the user typed. If it is a link
  of your app, `code.text().parse::<Link>()` gives the screen, as for
  [links](../docs/links.md) that open the app.

## In a browser

Browsers have no scanner with a live camera, and Everyrust doesn't draw one
([native first](../CLAUDE.md)). So a browser opens the camera app of a phone, as for a photo, with
`<input type="file" capture>`. The user takes a photo of the code, and `BarcodeDetector` reads it.
On a computer, the user chooses a file, such as a screenshot of a code.

- If the photo has no code that the browser can read, the answer is `PluginError::Failed`.
- It works in Chrome, Edge, Samsung Internet and the other browsers of Chromium on Android, macOS
  and ChromeOS, because they have `BarcodeDetector`.
- It doesn't work in Safari (also every browser on an iPhone), in Firefox, or in Chromium on Windows
  and Linux. There the answer is `PluginError::Unavailable` before anything opens, so say what to do
  instead, such as to type the code.
- If the browser can't read any of the formats of `ScanCode::only`, it is `Unavailable` too.

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_scan` |
| `apple/project.yml` | `EveryrustScan`, in `swift/EveryrustScan` |
| `AppMain.swift` | `import EveryrustScan`, `ScanPlugin()` |
| Gradle | `:everyrust-scan`, in `android/everyrust-scan` |
| `MainActivity.kt` | `import com.everyrust.scan.ScanPlugin`, `ScanPlugin()` |

**iOS** shows a text of yours when it asks for the camera. Add it to `apple/App/Info.plist`. Without
it, the answer is `PluginError::Failed`, which says so:

```xml
<key>NSCameraUsageDescription</key>
<string>To scan the code on your ticket.</string>
```

If the user says no, the answer is `PluginError::Denied`, now and every other time, because iOS asks
only once. Offer `OpenSettings` of [`everyrust_share`](../everyrust_share). The same text is for
[`TakePhoto`](../everyrust_photos/README.md#the-camera), so if the app has both, say both in it.

**Android** needs no permission. The scanner is a screen of Google Play services, which has the
camera, and the app gets only the code. Google Play services downloads the scanner the first time an
app needs it, once for all apps. For an app from Google Play, it comes with the app, because of the
manifest of the plugin.

**A browser** needs only the first step.

[`examples/tea-shop`](../examples/tea-shop) uses it: "Scan" on the list of teas reads a QR code
with the link of a tea, such as `teashop://teas/mint`, and opens it.

## Native first

- **iOS:** `DataScannerViewController` is the scanner of VisionKit. It is only the camera, with what
  it finds, so the plugin shows it full screen, in a navigation bar with the system's Cancel button.
  It answers with the first code, as Google's scanner does, so the user doesn't tap the code.
- **Android:** Google's code scanner is not a part of Material 3, but it is the scanner of the
  platform, as the photo picker is. It looks the same in each app, and the plugin doesn't change it.
- **Browser:** there is no scanner, see [in a browser](#in-a-browser).

## Limits

- Not tried yet on an iPhone, an Android phone or in a browser.
- No live picture of the camera inside a screen of the app, such as a square to scan in a form.
  That would be a view, with `AVCaptureVideoPreviewLayer` on iOS and CameraX on Android, and is a
  separate feature.
- One code for each scan. To scan many, such as in a shop, ask again after each one.
- No text, such as a phone number on a card, even though VisionKit can read text.
- The app can't say what the scanner shows, such as a title, or turn on the torch. Each platform
  shows what it has.
- On Android without Google Play services, there is no scanner, even though the phone has a camera,
  and the answer is `PluginError::Unavailable`. Another scanner would be a screen that Everyrust
  draws, against [native first](../CLAUDE.md).

To write a plugin of your own, see [Plugins](../docs/plugins.md).
