# Everyrust Sound

A plugin that plays and records sound, with the player and the recorder of each platform:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `SoundPlayer`, a player in the screen | AVKit's `AVPlayerViewController` | Media3's `MiniController`, with Material 3 | `<audio controls>` |
| `PlaySound`, a short sound without a player | `AVAudioPlayer`, in the `ambient` audio session | Media3's `ExoPlayer`, as a sound of the system, without audio focus | `HTMLAudioElement` |
| `RecordSound` and `StopRecording` | `AVAudioRecorder`, AAC in M4A | `MediaRecorder`, AAC in M4A | `MediaRecorder` with `getUserMedia`: M4A, or Opus in WebM or Ogg |
| Asks the user | For the microphone, the first time | For the microphone, the first time | For the microphone, as the browser decides |
| Shows that it records | The microphone dot of iOS | The microphone dot of Android | The browser's own sign, in the tab |

```rust,ignore
use everyrust_sound::{PlaySound, RecordSound, Recording, SoundPlayer, StopRecording};

// In `view`, a player with its own buttons:
column.child(SoundPlayer::new("https://shop.example/teas/mint.m4a", "How mint tea is made"))

// In `update`, a short sound when the order is sent:
Event::OrderSent => return PlaySound::bytes(include_bytes!("../assets/sent.m4a")).request().then_send(Event::Played),

// To record, when the user presses your button for it:
Event::RecordPressed => return RecordSound::new().request().then_send(Event::RecordStarted),
Event::RecordStarted(Ok(())) => model.is_recording = true,
Event::RecordStarted(Err(PluginError::Denied)) => { /* Say how to allow the microphone in the settings. */ }
Event::RecordStarted(Err(PluginError::Unavailable)) => { /* There is no microphone. */ }
Event::StopPressed => return StopRecording::new().request().then_send(Event::RecordStopped),
Event::RecordStopped(Ok(Some(recording))) => model.message = Some(recording),

// And to listen to it:
column.child(recording.player("Your message"))
```

## The player

`SoundPlayer::new(url, title)` is the player of the platform, with its own buttons. The `url` is an
`https` URL, a [`Recording`](#recording), or a file from [`everyrust_files`](../everyrust_files).
AAC in an M4A file and MP3 play everywhere.

- **iOS** has no player only for sound. `AVPlayerViewController` is the player of AVKit, the same as
  for a [video](../everyrust_ui/README.md), and the one that the Files app shows for a sound. It has
  no picture, so it is 2 by 1, which is enough for its buttons. VoiceOver reads the title.
- **Android:** `MiniController` of Media3's Material 3 library is a card with the title, the button
  to play and pause, and how far it is. A tap on the card plays or pauses too.
- **Browser:** `<audio controls>`, with the browser's own buttons.

It starts when the user presses play. While it plays, the music of other apps stops, as in other
apps, and it plays when the iPhone is set to silent. It stops when the app leaves the screen, when
there is a call, and on Android when the headphones are pulled out.

## Short sounds

`PlaySound::url(url)` or `PlaySound::bytes(include_bytes!(...))` plays a sound without a player, such
as when something is done. The answer comes when it has played to the end.

- It plays along with the music of other apps, and doesn't stop it.
- It is quiet when the iPhone is set to silent (the `ambient` audio session), and on Android when
  the phone is silent (it is a sound of the system, `USAGE_ASSISTANCE_SONIFICATION`). A browser plays
  it anyway.
- It reads the whole file first, so keep it to a few seconds. The bytes of `PlaySound::bytes` go
  to the platform each time it plays.
- In a browser, it plays only after the user pressed something on the page. Before, the answer is
  `PluginError::Failed`.

## Recording

`RecordSound::new()` starts to record from the microphone, and `StopRecording::new()` stops it and
gives a `Recording`. Everyrust draws no button for it: make your own from the widgets that you have,
such as a `Button` with "Record a message", and then "Stop". While it records, the platform shows
its own sign that the microphone is on.

- **The answer of `RecordSound`** comes when it records. It is `PluginError::Denied` if the user did
  not allow the microphone, now or before, `PluginError::Unavailable` if there is no microphone or a
  browser can't record, and `PluginError::Failed` if it records already.
- **The answer of `StopRecording`** is the `Recording`, or `None` if nothing was recording. On
  Android, a recording that stops right after it started has no file, and the answer is
  `PluginError::Failed`.
- **The file** is AAC in an M4A file on iOS and Android, mono, about 0.5 MB for each minute. In a
  browser, it is what the browser records: M4A in Safari and Chrome, and Opus in a WebM or Ogg file
  in Firefox and older browsers. `recording.kind()` says which, such as `audio/mp4`, for the server.
- **It is gone** when the app starts again. To keep it, `recording.read()` gives its bytes, and on
  iOS and Android `recording.path()` gives its place, to read a part at a time.
- **Other sound:** while it records, the music of other apps is quiet, and comes back after.
- **In the background,** the platforms give the app no more sound from the microphone. Stop it when
  the app goes to the background, with [`Phase`](../everyrust_ui/README.md#the-app-in-the-background).

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_sound` |
| `apple/project.yml` | `EveryrustSound`, in `swift/EveryrustSound` |
| `AppMain.swift` | `import EveryrustSound`, `SoundPlugin()` |
| Gradle | `:everyrust-sound`, in `android/everyrust-sound` |
| `MainActivity.kt` | `import com.everyrust.sound.SoundPlugin`, `SoundPlugin()` |

**iOS** shows a text of yours when it asks for the microphone. Add it to `apple/App/Info.plist`.
Without it, `RecordSound` answers `PluginError::Failed`, which says so. The player and short sounds
need nothing.

```xml
<key>NSMicrophoneUsageDescription</key>
<string>To record a message for the card of a gift.</string>
```

If the user says no, the answer is `PluginError::Denied`, now and every other time, because iOS asks
only once. Offer `OpenSettings` of [`everyrust_share`](../everyrust_share).

**Android:** the plugin adds the permission `RECORD_AUDIO` to the manifest of the app, and asks the
user for it when the app starts to record. After the user said no twice, Android doesn't ask any
more, and the answer is `PluginError::Denied`. The plugin also says that the app works without a
microphone, so Google Play doesn't hide it from devices without one.

**A browser** needs only the first step. It records only on a page with `https` or on `localhost`.

[`examples/tea-shop`](../examples/tea-shop) uses it: a gift card can have a message that the user
records, and listens to before sending the order.

## Native first

- **The player:** each platform's own. iOS has no player only for sound, so it is the player of AVKit,
  as Apple's Files app shows it. Android's is the one of Media3's Material 3 library. A browser has
  `<audio>`.
- **No recording screen:** none of the platforms has one for apps, so there is none. The app builds
  its button from its widgets, and the platform shows that the microphone is on.
- **Audio sessions and focus:** each platform's rules, as its own apps follow them. See
  [the player](#the-player) and [short sounds](#short-sounds).

## Limits

- Not tried yet on an iPhone, an Android phone or in a browser.
- No playing in the background, with the controls on the lock screen and in Now Playing on iOS
  or the media notification on Android. That needs a background mode on iOS and a
  `MediaSessionService` on Android, and is a separate feature.
- No level of the microphone while it records, such as for a meter.
- No pause of a recording, and only one recording at a time.
- The app doesn't know how far the player is, and can't start or stop it.
- A short sound can't be stopped.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
