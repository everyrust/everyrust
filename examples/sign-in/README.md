# Sign in

A small app that signs in with Apple, Google or a passkey, with
[`everyrust_sign_in`](../../everyrust_sign_in), and shows what an app of yours sends to its server.
**It has no server, so nobody checks who the user is.**

It also signs in with a browser, and shows a web page inside the screen, with
[`everyrust_web_view`](../../everyrust_web_view).

The app is in [`shared/src/lib.rs`](./shared/src/lib.rs).

## Try it in a browser

Passkeys, the sign-in with a browser and the web page need no account and no set-up. The sign-in
with a browser goes to a pretend server, which takes any email and password.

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

Without that, the app shows the buttons, and an error if you press one. The sign-in with a browser
and the web page work without it.
