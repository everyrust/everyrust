# Frame rate

SwiftUI, Compose and the browser draw every frame, so the platform and the screen set the
limit. Everyrust sets none of its own.

**Next task: measure on real phones.** Until then, don't promise a frame rate.

## What we know

- **iPhone:** without `CADisableMinimumFrameDurationOnPhone`, an iPhone limits the animations
  of an app to 60 Hz. The examples and new apps have that key now. Nothing is measured, as the
  simulator can't show it.
- **Android:** measured on 24 December 2026, in the emulator on a Mac with an M3 Pro, with a
  release build of `notes-native`. We flung the list of 10,000 rows, and Android's own
  Settings as a reference.

  | Run | Our list | Settings |
  | --- | --- | --- |
  | Screen at 60 Hz | 59 fps | 60 fps |
  | Screen at 120 Hz, calmest round | 120 fps | 117 fps |
  | Screen at 120 Hz, all 4 rounds with it | 103 fps | 95 fps |
  | Screen at 120 Hz, repeated on a busy Mac | 83 fps | 62 fps |

  The list can reach 120 fps. The results vary too much to say that it stays there.
- **Browser:** not measured.

## To do

- [ ] Fling the list on an Android phone with a 120 Hz screen, several times.
- [ ] Do the same on an iPhone Pro, with the Animation Hitches template of Instruments.
- [ ] Measure how long it takes to open the tab with 10,000 rows. It skipped frames in the
      emulator, and that is where Rust builds, compares and sends the most.
- [ ] Do the same in a browser, with the performance panel of its developer tools.

## Measure on Android

Use a release build. A debug build of Compose is much slower. Sign it with your debug key,
install it, and open the tab "10,000 rows". Then:

```sh
app=com.everyrust.examples.notes
adb shell cmd package compile -f -m speed $app
adb shell dumpsys display | grep renderFrameRate   # is the screen at 120 Hz?
adb shell dumpsys gfxinfo $app reset
adb shell input swipe 540 1800 540 600 120
adb shell dumpsys gfxinfo $app framestats
```

At 120 Hz, a frame has 8.3 ms. Measure another app in turns with ours, so that you notice
when the device is the slow part.
