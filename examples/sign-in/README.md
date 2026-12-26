# Sign in

A small app that signs in with Apple, Google or a passkey, with
[`everyrust_sign_in`](../../everyrust_sign_in), and shows what an app of yours sends to its server.
**It has no server, so nobody checks who the user is.**

The app is in [`shared/src/lib.rs`](./shared/src/lib.rs).

## Try passkeys in a browser

This needs no account and no set-up:

```sh
cargo run -p sign_in_example_web
```

## Try the rest

[Set up Apple, Google and your website](../../everyrust_sign_in/README.md#set-up-apple) first. Put your
ids at the top of `shared/src/lib.rs`, and in `apple/project.yml` and `apple/App/Info.plist`. Change
`com.everyrust.examples.signin` to an id of your own in `apple/project.yml` and
`android/app/build.gradle.kts`.

```sh
cd apple && xcodegen && open SignInExample.xcodeproj
cd android && ./gradlew :app:installDebug
```

Without that, the app shows the buttons, and an error if you press one.
