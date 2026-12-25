# Push

A small app that turns on push notifications with [`everyrust_push`](../../everyrust_push), shows the
address of the device, and the link of the notification that you tapped. An app of yours gives the
address to its server. Here you copy it, and send with your own tool.

The app is in [`shared/src/lib.rs`](./shared/src/lib.rs). It has no version for browsers.

## Try it without an account

Run it on an iOS simulator:

```sh
cd apple && xcodegen && open PushExample.xcodeproj
```

Turn on the notifications in the app, and then:

```sh
xcrun simctl push booted com.everyrust.examples.push push.json
```

## Try it with your accounts

[Set up Apple and Firebase](../../everyrust_push/README.md#set-up-apple) first. Change
`com.everyrust.examples.push` to an id of your own in `apple/project.yml` and
`android/app/build.gradle.kts`. Git ignores `android/app/google-services.json`.

```sh
cd android && ./gradlew :app:installDebug
```

Without `google-services.json` the app starts, and says that notifications are not available.
