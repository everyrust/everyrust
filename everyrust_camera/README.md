# Everyrust Camera

A plugin that shows the live picture of the camera inside a screen of the app, in the layout like a
map, and takes a photo from it:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| The picture | `AVCaptureSession`, with `AVCaptureVideoPreviewLayer` | CameraX, with `CameraXViewfinder` of `camera-compose` | A `<video>`, with `getUserMedia` |
| A photo | `AVCapturePhotoOutput` | `ImageCapture` of CameraX | The picture of the `<video>`, on a `<canvas>` |
| Asks the user | The first time the view is shown | When the view is shown, until the user says no for good | When the view is shown, as the browser decides |

For a photo with the camera of the platform, full screen, use
[`TakePhoto`](../everyrust_photos/README.md#the-camera) instead, which needs less. For a QR code or
a barcode, use [`everyrust_scan`](../everyrust_scan). This plugin is for a screen that has the
camera in it, such as a form with a square for a photo of a receipt.

```rust,ignore
use everyrust_camera::{Camera, CameraEvent, Capture, Facing};

// In `view`. The app draws its own buttons, with the widgets it has:
Column::new()
    .child(Camera::new("Your receipt").on_event(Event::Camera))
    .child(Button::new("Take photo", Event::ShutterPressed))
// The camera above the screen, which looks at the user:
Camera::new("You").facing(Facing::Front).on_event(Event::Camera)

// In `update`:
Event::Camera(CameraEvent::Started) => model.is_camera_on = true,
Event::Camera(CameraEvent::Denied) => { /* Say what the camera is for, and offer the settings. */ }
Event::Camera(CameraEvent::Unavailable) => { /* Let the user pick a photo instead. */ }
Event::ShutterPressed => return Capture::new().request().then_send(Event::Captured),
Event::Captured(Ok(photo)) => model.receipt = Some(photo),
```

- **On and off:** the camera is on while the view is on the screen and the app is in the
  foreground. When the view leaves the screen, or the app goes to the background, it is off. In a
  browser, it is off while the tab is hidden, too.
- **Asks when it is shown:** the user opened the screen with the camera, so the view asks for the
  camera when it appears, and not before. If the user says no, now or before, the view shows
  nothing and sends `CameraEvent::Denied`. It draws nothing of its own about it, so say in the app
  what the camera is for, and offer `OpenSettings` of [`everyrust_share`](../everyrust_share).
- **Events:** `Started` when the picture is there, also again after the camera was off.
  `Unavailable` when there is no such camera, such as in the iOS Simulator or on a computer without
  one, or another app has it.
- **The picture fills the view,** whose shape is `ratio(3, 4)` unless the app says another, so its
  edges can be cut off. The view takes the whole free width.
- **A photo:** `Capture` takes one from the camera that is on, upright as the user holds the
  device. It is the whole picture of the camera, so it can show a little more at the edges than the
  view. It is a JPEG file in the app, without the place or anything else that the camera wrote, and
  it is gone when the app starts again. `photo.read()` gives its bytes, and `photo.image(label)`
  shows it. Its longer side has at most 2048 pixels, or what `Capture::new().max_side(...)` says.
- **Errors of `Capture`:** `PluginError::Denied` if the user did not allow the camera, and
  `PluginError::Failed` if no camera is on, such as before `Started`.
- **One at a time:** a device has one camera on at a time, so show one `Camera` at a time.
  `Capture` takes the photo from the one that started last.
- **Nothing drawn by us:** no shutter button, frame, flash or switch of the camera. The app makes
  them from its own widgets, such as a `Button` that sends `Capture`, and one that changes `facing`.

## In a browser

The view is a plain `<video>` without controls, which shows the stream of `getUserMedia`. The
browser asks the user in its own way, and some show that the camera is on, in the tab or the address
bar.

- **HTTPS:** browsers give the camera only to pages on HTTPS and on `localhost`. Elsewhere, the
  event is `Unavailable`.
- **Facing:** the browser takes the camera that faces that way if there is one, and the only one of
  a computer otherwise.
- **The picture is not mirrored,** also of the camera that faces the user, because a `<video>`
  shows it as it is.

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_camera` |
| `apple/project.yml` | `EveryrustCamera`, in `swift/EveryrustCamera` |
| `AppMain.swift` | `import EveryrustCamera`, `CameraPlugin()` |
| Gradle | `:everyrust-camera`, in `android/everyrust-camera` |
| `MainActivity.kt` | `import com.everyrust.camera.CameraPlugin`, `CameraPlugin()` |

**iOS** shows a text of yours when it asks for the camera. Add it to `apple/App/Info.plist`. Without
it, the view sends `CameraEvent::Unavailable`, and the log says why:

```xml
<key>NSCameraUsageDescription</key>
<string>To take a photo of your receipt.</string>
```

The same text is for [`TakePhoto`](../everyrust_photos/README.md#the-camera) and
[`everyrust_scan`](../everyrust_scan), so if the app has them too, say all of it in one text.

**Android** gets the permission `CAMERA` from the manifest of the plugin, and the view asks for it.
The manifest also says that the app works without a camera on the back, so that Google Play offers
it to such devices. When an app has the permission `CAMERA`, Android wants it for `TakePhoto` of
`everyrust_photos` too, and `everyrust_photos` asks for it then.

**A browser** needs only the first step.

## Native first

- **iOS:** SwiftUI has no view for the camera, so the plugin shows `AVCaptureVideoPreviewLayer`,
  which is the picture of `AVFoundation`, in a `UIViewRepresentable`. It fills the view, as in the
  Camera app, and turns with the device with `AVCaptureDevice.RotationCoordinator`. On a phone with
  several cameras on the back, the system changes between them by itself, such as for a close
  picture.
- **Android:** `CameraXViewfinder` is the composable of CameraX for Compose, so there is no
  `PreviewView` in an `AndroidView`. Material 3 has no part for the camera, and the plugin adds
  nothing.
- **Browser:** a `<video>`, as above.

## Limits

- Not tried yet on an iPhone, an Android phone or in a browser.
- No video, zoom, focus by a tap, torch or flash, and nothing that reads the frames, such as for
  codes or faces.
- The photo is not cut to the shape of the view.
- An app can't know which cameras the device has before it shows the view. `Unavailable` says it.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
