# Everyrust Unlock

A plugin that asks who holds the device, with a face, a finger or the screen lock, on the platform's
own screen.

```rust,ignore
use everyrust_unlock::{ReadLock, Unlock};

// In `update`:
ReadLock {}.request().then_send(Event::LockRead)
Unlock::new("Show your orders").request().then_send(Event::Unlocked)
```

## Ask the user

`Unlock` answers with `true` if it is the user, and with `false` if they closed the screen or were
not recognised. If the face or the finger does not work, the platform asks for the passcode itself.
It is `PluginError::Unavailable` if the device has no screen lock.

`ReadLock` shows nothing, and says which words to use on a button:

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Uses | LocalAuthentication | `BiometricPrompt`, and before Android 10 the screen for the PIN | A passkey |
| `ReadLock` | `FaceId`, `TouchId` or `ScreenLock` | `ScreenLock` | `ScreenLock` |
| Shows your reason | With Touch ID and the passcode | Yes | No |

- **Without a screen lock,** don't offer to lock anything. A user can also turn it off later, so ask
  again with `ReadLock` when the app
  [comes back](../everyrust_ui/README.md#the-app-in-the-background).
- **Lock again** when the app goes to the background. The plugin does not remember that the user
  unlocked something; your model does.

## What it protects

It hides a screen from somebody who holds the unlocked phone of the user. It does not encrypt
anything, and a server can't check the answer. To sign in, use a passkey of
[`everyrust_sign_in`](../everyrust_sign_in).

In a browser, the first time makes a passkey for the website, which no server knows. Its id is in
`localStorage`. Anybody who can open the developer tools can go around it. It needs `https` or
`localhost`.

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_unlock` |
| `apple/project.yml` | `EveryrustUnlock`, in `swift/EveryrustUnlock` |
| `AppMain.swift` | `import EveryrustUnlock`, `UnlockPlugin()` |
| Gradle | `:everyrust-unlock`, in `android/everyrust-unlock` |
| `MainActivity.kt` | `import com.everyrust.unlock.UnlockPlugin`, `UnlockPlugin()` |

iOS also needs a text for Face ID in `Info.plist`:

```xml
<key>NSFaceIDUsageDescription</key>
<string>So that only you can see your orders.</string>
```

[`examples/tea-shop`](../examples/tea-shop) locks the past orders with it.
