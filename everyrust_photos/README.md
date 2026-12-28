# Everyrust Photos

A plugin that lets the user pick photos and videos, and take photos, with the picker and the camera
of each platform:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `PickPhotos` | `PHPickerViewController` | Photo Picker | `<input type="file">` |
| `PickVideos` | The same, with only videos | The same, with only videos | The same, with `accept="video/*"` |
| `PickMedia` | The same, with both | The same, with both | The same, with both |
| `TakePhoto` | `UIImagePickerController` | The camera app | The same with `capture`, which opens the camera of a phone |

```rust,ignore
use everyrust_photos::{PickPhotos, TakePhoto};

// In `update`:
Event::AddPressed => return PickPhotos::up_to(3).request().then_send(Event::Picked),
Event::CameraPressed => return TakePhoto::new().request().then_send(Event::Taken),
Event::Picked(Ok(photos)) => model.photos.extend(photos),
Event::Picked(Err(error)) => model.problem = Some(error.to_string()),

// In `view`:
photo.image("Your photo for the card")
```

- **Picking needs no permission:** the picker is not a part of your app. The app gets only what the
  user picks.
- **The camera needs one on iOS,** which [asks the user](#the-camera) the first time.
- **Closed:** the answer is an empty list if the user picks nothing, and `None` if they take no
  photo.
- **A copy as JPEG:** each photo is upright, and has nothing of what the camera wrote in it, such
  as the place. The longer side has at most 2048 pixels, or what you set with `max_side`.
- **To send or keep a photo,** read it: `photo.read().then_send(Event::PhotoRead)` gives the
  bytes of the file. **The copy is gone when the app starts again,** so don't save its URL.

## Videos

```rust,ignore
use everyrust_photos::{Media, PickMedia, PickVideos};

// In `update`:
Event::VideoPressed => return PickVideos::one().request().then_send(Event::VideoPicked),
Event::VideoPicked(Ok(videos)) => model.video = videos.into_iter().next(),
// Photos and videos together, each a `Media::Photo` or a `Media::Video`:
Event::AlbumPressed => return PickMedia::up_to(10).request().then_send(Event::MediaPicked),

// In `view`, the player of the platform, with the shape of the video:
video.player("Your video for the card")
```

- **A video is a file,** and not bytes in the answer, because it can have hundreds of MB. Give its
  `url` to `Video`, or use `player`, which does that with the right shape.
- **The whole video:** it is not made smaller. On iOS and Android, the app gets a copy of the file,
  which is gone when the app starts again, as with photos. A browser gives the file of the user
  itself.
- **Its size and length:** `width`, `height` and `duration`, as it is shown, so a video that was
  taken upright is higher than wide.
- **The format is the one of the camera,** such as HEVC in a `.mov` file from an iPhone. Each phone
  plays its own videos, but a browser can't play all of them. Then it knows neither the size nor the
  length, and they are 0.
- **To send it,** `video.read()` gives the bytes, all at once in the memory. Look at the
  `duration` first.

## The camera

**iOS** shows a text of yours when it asks the user. Add it to `apple/App/Info.plist`. Without it,
the answer is an error that says so:

```xml
<key>NSCameraUsageDescription</key>
<string>To put your photo on the card of a gift.</string>
```

If the user says no, the answer is `PluginError::Denied`, now and every other time, because iOS asks
only once. Say so next to the button, and offer `OpenSettings` of
[`everyrust_share`](../everyrust_share):

```rust,ignore
Event::Taken(Err(PluginError::Denied)) => model.is_camera_denied = true,
Event::SettingsPressed => return OpenSettings {}.request().then_send(Event::Opened),
```

iOS starts the app again when the user changes this in the settings.

**Android** needs no permission, because the camera app takes the photo. But if another part of your
app has `android.permission.CAMERA` in its manifest, Android wants it here too. The plugin then asks
the user, and the answer can be `Denied`.

**A browser** on a computer has no camera for this, and lets the user choose a file.

The photo is only in your app, and not among the photos of the user.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_photos` |
| `apple/project.yml` | `EveryrustPhotos`, in `swift/EveryrustPhotos` |
| `AppMain.swift` | `import EveryrustPhotos`, `PhotosPlugin()` |
| Gradle | `:everyrust-photos`, in `android/everyrust-photos` |
| `MainActivity.kt` | `import com.everyrust.photos.PhotosPlugin`, `PhotosPlugin()` |

[`examples/tea-shop`](../examples/tea-shop) uses it for the photo and the video on the card of a
gift.

## Limits

- The iOS Simulator opens the camera, but can't take a photo. Use an iPhone for that.
- No live picture of the camera inside a screen, such as to scan a code, and no recording of a video.
- For a photo, the original file, a transparent background and movement are lost. A Live Photo is a
  photo.
- A video is not made smaller or put into another format.
- The app is not told while a photo or video comes from iCloud or Google Photos, or while a long
  video is copied, which can take a while.
- A browser reads only the kinds that it can show. Chromium can't read HEIC files.
- A browser can't stop the user from choosing too many. Only the first ones are taken.
- After a [hot reload](../everyrust_cli/README.md#hot-reload) in a browser, the copies are gone.
- If Android ends the app while the picker or the camera is open, the app starts from the beginning.
