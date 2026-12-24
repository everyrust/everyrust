# Frame rate

SwiftUI, Compose and the browser draw every frame, so the platform and the screen set the
limit.

Everyrust asks Android for the fastest rate of the screen, and new iPhone apps have the key that
allows 120 Hz.

## What we know

- **iPhone:** without `CADisableMinimumFrameDurationOnPhone`, an iPhone limits the animations
  of an app to 60 Hz. The examples and new apps have that key now. Nothing is measured, as the
  simulator can't show it.
- **Android phone:** measured on 24 December 2026, on a OnePlus CPH2569 with Android 15 and a
  120 Hz screen, with a release build of `notes-native`.

  | What we did | Mean | Frames skipped |
  | --- | --- | --- |
  | Fling 10,000 rows, before Everyrust asked for 120 Hz | 60 fps | every second one |
  | Fling 10,000 rows | 120 fps | 0.1% |
  | Fling the "Pictures" tab, photos loaded | 119 fps | 0.6% |
  | Shuffle the "Pictures" tab | 112 fps | 2.5% |
  | Open and close an accordion | 95 fps | 6.4% |
  | Fling Android's own Settings | 120 fps | 0% |

  At 120 Hz, the main thread needed 2 to 4 ms for a typical frame, of the 8.3 ms that it has.
  Animations are short, so a few skipped frames change their mean a lot. Opening the tab with
  10,000 rows has one slow frame of 40 to 55 ms. We don't know why yet.

  The battery was at 2 to 19%, and one phone doesn't stand for all.
- **Why it was 60:** the system had a limit of 60 Hz for our window, which our code didn't set.
  Now `EveryrustApp` asks for the fastest mode with the same resolution. The screen still goes
  back to 60 Hz at rest. An app that sets `preferredDisplayModeId` itself keeps its choice. We
  haven't measured what this costs in battery.
- **Android emulator:** its results vary too much to use.
- **Browser:** not measured.

## To do

- [ ] Measure how much more battery it uses.
- [ ] Measure on an Android phone of another maker, and with a full battery.
- [ ] Do the same on an iPhone Pro, with the Animation Hitches template of Instruments.
- [ ] Find out what takes the time when the tab with 10,000 rows opens.
- [ ] Do the same in a browser, with the performance panel of its developer tools.

## Measure on Android

Use a release build. A debug build of Compose is much slower. Sign it with your debug key,
install it, and open the tab "10,000 rows" or "Pictures". Wait until the photos are there.
Then:

```sh
app=com.everyrust.examples.notes
adb shell cmd package compile -f -m speed $app
adb shell dumpsys display | grep renderFrameRate   # is the screen at 120 Hz?
adb shell dumpsys gfxinfo $app reset
adb shell input swipe 540 1800 540 600 120
adb shell dumpsys gfxinfo $app framestats
```

Android keeps the last 120 frames only, so read them after each fling. Don't swipe along the
edge of the screen, because that means "back". At 120 Hz, a frame has 8.3 ms. Measure another
app in turns with ours, so that you notice when the device is the slow part.
