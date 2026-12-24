# Everyrust Photos

A plugin that lets the user pick photos, with the picker of each platform:

| iOS | Android | Browser |
| --- | --- | --- |
| `PHPickerViewController` | Photo Picker | `<input type="file">` |

```rust,ignore
use everyrust_photos::PickPhotos;

// In `update`:
Event::AddPressed => return PickPhotos::up_to(3).request().then_send(Event::Picked),
Event::Picked(Ok(photos)) => model.photos.extend(photos),
Event::Picked(Err(error)) => model.problem = Some(error.to_string()),

// In `view`:
photo.image("Your photo for the card")
```

- **No permission:** the picker is not a part of your app. The app gets only what the user picks.
- **Closed:** the answer is an empty list if the user picks nothing.
- **A copy as JPEG:** each photo is upright, and has nothing of what the camera wrote in it, such
  as the place. The longer side has at most 2048 pixels, or what you set with `max_side`.
- **To send or keep a photo,** read it: `photo.read().then_send(Event::PhotoRead)` gives the
  bytes of the file. **The copy is gone when the app starts again,** so don't save its URL.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_photos` |
| `apple/project.yml` | `EveryrustPhotos`, in `swift/EveryrustPhotos` |
| `AppMain.swift` | `import EveryrustPhotos`, `PhotosPlugin()` |
| Gradle | `:everyrust-photos`, in `android/everyrust-photos` |
| `MainActivity.kt` | `import com.everyrust.photos.PhotosPlugin`, `PhotosPlugin()` |

[`examples/tea-shop`](../examples/tea-shop) uses it for the card of a gift.

## Limits

- Only photos, no videos. The original file, a transparent background and movement are lost.
- The app is not told while a photo comes from iCloud or Google Photos, which can take a while.
- A browser reads only the kinds that it can show. Chromium can't read HEIC files.
- A browser can't stop the user from choosing too many. Only the first ones are taken.
- After a [hot reload](../everyrust_cli/README.md#hot-reload) in a browser, the copies are gone.
- If Android ends the app while the picker is open, the app starts from the beginning.
