# Everyrust Sign In

A plugin to sign in with Apple, with Google, or with a passkey, on the platform's own screens.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `AppleButton` | `SignInWithAppleButton` | Shows nothing | Apple's script |
| `GoogleButton` | Google's button | Credential Manager, with a Material 3 button | Google's script |
| `CreatePasskey`, `UsePasskey` | AuthenticationServices | Credential Manager | WebAuthn |

```rust,ignore
use everyrust_sign_in::{AppleButton, CreatePasskey, GoogleButton, SignOutOfGoogle, UsePasskey};

// In `view`:
AppleButton::new(&model.nonce).web(SERVICES_ID, REDIRECT_URL).node(Event::AppleDone)
GoogleButton::new(CLIENT_ID, &model.nonce).ios_client_id(IOS_CLIENT_ID).node(Event::GoogleDone)

// In `update`:
UsePasskey::new(options_of_your_server).request().then_send(Event::PasskeyUsed)
```

[`examples/sign-in`](../examples/sign-in) is a small app with all of them.

## You need a server

**What the app gets proves nothing until your server has checked it.** Never let somebody in because
the app says so.

1. The app asks your server for a nonce, or for the options of a passkey. Both are random, and work
   once.
2. The user signs in, and the app sends the token or the JSON to your server.
3. Your server checks it, and starts a session. Keep the key of the session in
   [`SecureStorage`](../everyrust_ui/README.md#http-and-storage).

For a token of [Apple](https://developer.apple.com/documentation/signinwithapple/verifying-a-user) or
[Google](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token), check the
signature, `iss`, `aud`, `exp` and the `nonce`. The user is `sub`, and not the email address, which
can change. For passkeys, take a WebAuthn library, such as
[`webauthn-rs`](https://crates.io/crates/webauthn-rs) in Rust.

## What to know

- **If the user closes the screen,** a button sends no event, and a passkey gives `None`.
- **Apple gives the name only the first time,** so keep it then.
- **Apple wants a choice.** An app in the App Store with Google's button also needs another way to sign
  in that keeps the user's data private, such as Apple's button. Read
  [rule 4.8](https://developer.apple.com/app-store/review/guidelines/#login-services).
- **On Android there is no Apple button,** because Apple has no library for it. Its users need Google, a
  passkey or a way of your own.
- **`SignOutOfGoogle`** makes the device forget the account. Your server ends its session itself.
- `.sign_up()` and `.or_continue()` change the words of a button. Google's button on iOS always says
  "Sign in with Google".
- **`Unavailable`** means that something from the set-up is missing, or a phone without Google Play
  services. The log of the device often says more.
- The words of Google's button on Android are in English. To translate them, add strings with the names
  in [`everyrust_sign_in.xml`](../android/everyrust-sign-in/src/main/res/values/everyrust_sign_in.xml).

## Set up Apple

This needs a paid account of the Apple Developer Program.

- **iOS:** add the entitlement to the target in `apple/project.yml`, and your team to its settings.

  ```yaml
  entitlements:
    path: App/App.entitlements
    properties:
      com.apple.developer.applesignin: [Default]
  settings:
    DEVELOPMENT_TEAM: YOUR_TEAM_ID
  ```

- **Browser:** in [Certificates, Identifiers & Profiles](https://developer.apple.com/account/resources),
  make a Services ID, turn on "Sign in with Apple", and add your website and a return URL. It has to be
  `https`, and Apple does not take `localhost`. Give both to `.web(…)`.

## Set up Google

In the [Google Cloud console](https://console.cloud.google.com/auth/clients), make a client id for each
platform, all in one project. They are not secret.

- **Web application:** always needed, and the one for `GoogleButton::new`. For a browser, add your
  website to the "Authorized JavaScript origins", and for tests `http://localhost` and
  `http://localhost:8080`, or the port that you give with `--port`.
- **Android:** with your `applicationId` and the SHA-1 of the key that signs the app. You don't write it
  in the app.
- **iOS:** with your bundle id. Give it to `.ios_client_id(…)`, and add it to `apple/App/Info.plist`
  the other way round. Google opens the app with it.

  ```xml
  <key>CFBundleURLTypes</key>
  <array>
      <dict>
          <key>CFBundleURLSchemes</key>
          <array><string>com.googleusercontent.apps.1234-ios</string></array>
      </dict>
  </array>
  ```

## Set up passkeys

A passkey is for one website, which is `rp.id` in the options. In a browser on that website, there is
nothing to set up, and `localhost` works too. An app needs a file on the website that names it.

- **iOS:** add `com.apple.developer.associated-domains: ["webcredentials:example.com"]` to the
  entitlements, and put this at `https://example.com/.well-known/apple-app-site-association`:

  ```json
  { "webcredentials": { "apps": ["YOUR_TEAM_ID.com.example.app"] } }
  ```

- **Android:** put this at `https://example.com/.well-known/assetlinks.json`, with the SHA-256 of the key
  that signs the app:

  ```json
  [{
    "relation": ["delegate_permission/common.handle_all_urls", "delegate_permission/common.get_login_creds"],
    "target": {
      "namespace": "android_app",
      "package_name": "com.example.app",
      "sha256_cert_fingerprints": ["AB:CD:…"]
    }
  }]
  ```

  Your server also has to accept the origin of an Android app, which is
  `android:apk-key-hash:…` and not the website.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_sign_in` |
| `apple/project.yml` | `EveryrustSignIn`, in `swift/EveryrustSignIn` |
| `AppMain.swift` | `import EveryrustSignIn`, `SignInPlugin()` |
| Gradle | `:everyrust-sign-in`, in `android/everyrust-sign-in` |
| `MainActivity.kt` | `import com.everyrust.signin.SignInPlugin`, `SignInPlugin()` |

**Google on iOS** is a package of its own, so that an app without it does not get Google's library: add
`EveryrustGoogleSignIn`, in `swift/EveryrustGoogleSignIn`, and `GoogleSignInPlugin()`.
