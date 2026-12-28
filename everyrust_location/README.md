# Everyrust Location

A plugin that says where the device is, with the platform's own location services. The platform
asks the user the first time.

```rust,ignore
use everyrust_location::CurrentLocation;

// In `update`, when the user presses the button for it:
CurrentLocation::new().request().then_send(Event::Located)
// Only roughly, such as for the weather:
CurrentLocation::new().approximate().request().then_send(Event::Located)

// And when it is there:
Event::Located(Ok(location)) => {
    model.near = (location.latitude(), location.longitude());
}
Event::Located(Err(PluginError::Denied)) => { /* Say how to allow it in the settings. */ }
Event::Located(Err(PluginError::Unavailable)) => { /* Let the user type a place. */ }
```

## Where the device is

`CurrentLocation` has one answer, a `Location`, with `latitude()`, `longitude()`, `accuracy()` in
metres, and the `time()` when the device was there. To know it again later, ask again. It does
not follow the device, and does nothing in the background.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Uses | Core Location, `requestLocation` | Fused Location of Google Play services, `getCurrentLocation` | Geolocation, `getCurrentPosition` |
| Asks the user | "While using the app", "Once", or "Don't allow" | "While using the app", "Only this time", or "Don't allow" | "Allow" or "Block", for the website |
| Approximate | "Precise Location" off | "Approximate" | The user can't choose |
| `PluginError::Denied` | The user said no, now or before, or a parent did | The user said no, now or before | The user blocked it |
| `PluginError::Unavailable` | Location services are off | Location is off, or no Google Play services | The page is not `https`, or the computer can't say |

- **Ask when the user presses a button** for it, such as "Near me", and not when the app starts.
  Then the user knows why the platform asks.
- **Precise or approximate:** the user can allow only an approximate location, off by up to a few
  kilometres on purpose. `is_precise()` says which one you got. If the app needs a precise one,
  such as for a delivery, say so, and that the user can change it in the settings of the app. The
  plugin does not ask again for a precise one.
- **After a no,** the platform does not ask again. Only the user can change it, in the settings.
- **Not found:** if the device does not find itself in time, such as deep inside a building, the
  answer is `PluginError::Failed`.
- **Privacy:** a location says a lot about the user. If you send it to a server, say so in the
  privacy form of the store.
- **Android without Google Play services,** such as on some phones from China or with another
  system, answers `PluginError::Unavailable`.

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_location` |
| `apple/project.yml` | `EveryrustLocation`, in `swift/EveryrustLocation` |
| `AppMain.swift` | `import EveryrustLocation`, `LocationPlugin()` |
| Gradle | `:everyrust-location`, in `android/everyrust-location` |
| `MainActivity.kt` | `import com.everyrust.location.LocationPlugin`, `LocationPlugin()` |

**iOS** needs a text in `Info.plist`, which the question shows. Without it, the answer is
`PluginError::Failed`.

```xml
<key>NSLocationWhenInUseUsageDescription</key>
<string>To show the shops near you.</string>
```

To have only an approximate location by default, also add `NSLocationDefaultAccuracyReduced` with
`<true/>`.

**Android:** the plugin asks for `ACCESS_COARSE_LOCATION`, an approximate location. For a precise
one, add this to `android/app/src/main/AndroidManifest.xml`. Without it, `CurrentLocation::new()`
gives an approximate location too.

```xml
<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
```

The Android part brings Google Play services into the app. Google Play asks about the location in
its privacy form.

**A browser** needs only the first step. The page must be `https`, or `localhost`.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
