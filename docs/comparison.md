# React Native, Flutter and Everyrust

Written on 24 and 25 December 2026, about React Native 0.89, Flutter 3.50 and the `main` branch of
Everyrust. We make Everyrust, so check what matters to you.

**In short:**

- For an app that you have to ship now, use **React Native** or **Flutter**. Everyrust is a
  prototype.
- On scrolling, all three are equally fast on the phone that we measured.
- [Heavy work in your own code](#heavy-work-in-your-own-code), such as sorting a long list, was 1.1
  to 5 times faster in Rust than in Dart. With a few hundred rows, nobody notices that.
- The reason to choose Everyrust is that you write everything in Rust, and people get the
  platform's own interface.

## How they work

| | React Native | Flutter | Everyrust |
| --- | --- | --- | --- |
| You write | TypeScript or JavaScript, with React | Dart | Rust |
| Who draws the UI | The platform's views, from [native components][rn-arch] | [Flutter's own engine][fl-faq] | SwiftUI, Compose with Material 3, or HTML elements |
| A button looks like | What you or a library style | Flutter's copy of Material or of iOS | The platform's own button |
| When the platform changes its look | Platform controls change, and what you styled doesn't | You wait for Flutter's copy | The controls change with the platform |
| Your code runs | In the Hermes engine, on [a thread of its own][rn-perf] | Compiled to machine code | Compiled to machine code, or to WebAssembly in a browser |

## What you get

| | React Native | Flutter | Everyrust |
| --- | --- | --- | --- |
| State | Used in many apps in the stores | Used in many apps in the stores | **Prototype**, not on crates.io |
| iOS and Android | Yes | Yes | Yes, from iOS 18 and Android 8 |
| Web | With [react-native-web][rn-other], made by the community | [Yes, on a canvas][fl-web] | Yes, with HTML elements. Tried in Chromium only |
| Windows, macOS, Linux | [Separate projects][rn-other] | [Yes][fl-faq] | No |
| See a change without a restart | Yes | [Yes][fl-faq] | Yes, but not on an iPhone with a cable |
| Your own drawing and animations | Yes | Yes, its strongest side | **No**, only those of the platform |
| Libraries for maps, camera, payment and so on | Many | Many | [Plugins](plugins.md), but only two so far. You write the others in Swift and Kotlin |
| Built in | Views, lists, HTTP | A large set of widgets | [Widgets][ours], HTTP, storage, secure storage, dates |
| Public website that search engines read | Use a web framework | [Not suitable][fl-web] | Not suitable |

## Speed

We made the same two lists with each of them: 10,000 rows of text, and 200 rows with two photos
each. We flung each list six times, on a OnePlus CPH2569 with Android 15 and a 120 Hz screen.

| Mean frames per second | React Native 0.89 | Flutter 3.47 | Everyrust |
| --- | --- | --- | --- |
| Text, as the framework comes | 60 | 60 | **119 to 120** |
| Photos, as the framework comes | 60 | 60 | **119** |
| Text, app asks for 120 Hz | 120 | 120 | 119 to 120 |
| Photos, app asks for 120 Hz | 120 | 120 | 119 |
| Skipped frames, when it asks for 120 Hz | none | none | 0.4 to 1.1% |

What this means:

- **Everyrust looks smoother on this phone because it asks for 120 Hz, and not because it draws
  faster.** This phone keeps an app at 60 Hz until it asks. Everyrust asks since this month.
- With a few lines of Kotlin, the other two get 120 as well. They even skipped fewer frames than
  Everyrust.
- Other phones don't need to have this limit.
- On an iPhone, the templates of all three have the key that allows 120 Hz.

| | React Native | Flutter | Everyrust |
| --- | --- | --- | --- |
| Memory, after the photos | 253 to 255 MB | 271 to 273 MB | 240 to 251 MB |
| Size of the APK, 64-bit ARM only | 18.5 MB | 16.0 MB | 10.6 MB |

The Everyrust app is `notes-native`, which has more screens than the other two. In a browser, its
WebAssembly file is 607 KB, or 234 KB compressed.

**Not measured:** starting the app, the time from a tap to the new screen, heavy work in
JavaScript, animations next to each other, battery, iPhone, and other phones. One phone and small
apps don't stand for all.

### Heavy work in your own code

We did five jobs in Dart and in Rust, on the same phone, on 25 December 2026. One release app ran
both, on the same thread and with the same data ([the code](./benchmarks/heavy-work)):

| Job | Dart 3.13 | Rust 1.100 | Rust is faster by |
| --- | --- | --- | --- |
| Read JSON with 100,000 sales, 8 MB | 126 to 161 ms | 29 ms | 4.4 to 5.5 times |
| Sort 500,000 sales by name and price | 1,111 to 1,155 ms | 253 to 261 ms | 4.3 to 4.6 times |
| Total 500,000 sales for each product, with tax | 24 to 25 ms | 11 to 12 ms | 2.1 to 2.2 times |
| Calculate with decimal numbers only | 42 ms | 31 ms | 1.3 times |
| Find a word in 500,000 names | 42 ms | 36 to 37 ms | 1.1 times |

Each time is the middle one of 11 rounds, and the range is from three runs of the app.

What this means:

- It matters for long lists and large answers from a server. Sorting takes a second in Dart, and a
  quarter of that in Rust.
- With a few hundred rows, both are too fast to notice a difference.
- **It compares the languages, and not whole apps.** Everyrust also describes the screen again
  after each event and sends the changes to the platform, which is not in these numbers.
- Flutter can do such work in another isolate, so that the screen stays smooth meanwhile.

## Which one to choose

- **React Native:** your team knows React or TypeScript, or you need many libraries and a
  native look.
- **Flutter:** you want the same design everywhere, a lot of your own drawing and animation, or
  desktop apps too.
- **Everyrust:** you want to write everything in Rust, your app works with a lot of data, you like
  the platform's own look, and you can live with a prototype that changes.
- **None of them:** a public website, or an app for one platform only. Use a web framework, or
  SwiftUI or Compose themselves.

## What Everyrust needs to catch up

1. A stable release that people can install.
2. More [plugins](plugins.md), such as for maps and push notifications.
3. Seeing a change without a full build.
4. Animations that the app controls.
5. Tests on more phones, on real iPhones, and in Safari and Firefox.

## How we measured

All were release builds, compiled ahead of time on the phone (`cmd package compile -m speed`). For
each fling, we read when the system showed each frame, which works the same for all three:

```sh
adb shell dumpsys SurfaceFlinger --timestats -clear -enable
adb shell input swipe 540 1800 540 600 120
adb shell dumpsys SurfaceFlinger --timestats -dump   # "present2present" of the app's layer
```

React Native used `FlatList` and `Image`, and Flutter used `ListView.builder` and
`Image.network`, both without other libraries for lists or images. React Native was built for
Android 16 instead of 17. We flung the photos once before measuring, so that most were loaded.
The rounds at 120 Hz were done twice for Flutter and Everyrust, and once for React Native. There
is more about our own numbers in [Frame rate](./frame-rate.md).

[rn-arch]: https://reactnative.dev/architecture/landing-page
[rn-perf]: https://reactnative.dev/docs/performance
[rn-other]: https://reactnative.dev/docs/out-of-tree-platforms
[fl-faq]: https://docs.flutter.dev/resources/faq
[fl-web]: https://docs.flutter.dev/platform-integration/web/faq
[ours]: ../everyrust_ui/README.md
