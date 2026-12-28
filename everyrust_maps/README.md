# Everyrust Maps

A plugin that shows a place on a map, with markers. Each platform shows its own map, and a browser
shows a link to the place in Google Maps.

```rust,ignore
use everyrust_maps::{Coordinate, Map, Marker};

// In `view`:
let shop = Coordinate::new(27.4728, 89.6390);
let map = Map::new("Our shop in Thimphu", shop, 800.0)
    .marker(Marker::new("shop", "Tea Shop", shop));

// Only to show it:
column.child(map)
// Or to know which marker the user tapped. The event has the id of the marker, here "shop":
column.child(map.on_tap(Event::MarkerTapped))
```

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Shows | MapKit's `Map` | Google Maps, with `maps-compose` | A link to Google Maps, for each marker |
| A marker | MapKit's `Marker`, with its title | Google's `Marker`, with its title above it after a tap | The text of the link |
| A tap on a marker | Selects it, and sends the event | Shows the title, and sends the event | Opens Google Maps in a new tab, and sends the event |
| Screen reader | VoiceOver reads the markers | TalkBack reads the markers | A link, or a list of links |
| Light and dark | The system's | The system's | The browser's |

- **The place:** the map shows at least `metres` around the center, in both directions. The user can
  move and zoom it. When the app gives another center or distance, the map goes there.
- **The size:** the map takes all the free width, and is 16 by 9. Change it with `.ratio(4, 3)`.
- **The label** says what the map shows, for VoiceOver and TalkBack. In a browser, it is the text of
  the link if there is no marker, and the name of the list if there are several.
- **The event** comes when the user taps a marker on Android, and when a marker gets selected on
  iOS. So on iOS, a tap on the marker that is already selected sends nothing. This is how MapKit
  works, and the platforms may differ here. In a browser, a click on the link of a marker sends
  the event, and the link opens too.
- **A browser** has no map control, and Everyrust does not draw one. One marker is one link, and
  several are a list of links. Without a marker, the link goes to the center, and a click on it
  sends nothing. The links are
  [Google Maps URLs](https://developers.google.com/maps/documentation/urls/get-started), the
  format of Google for every platform. On a phone with the Google Maps app, the app opens. They
  have no zoom, so Google Maps picks it, and not `metres`.

## Not yet

These are not in this version:

- The position of the user on the map.
- Routes.
- Groups of many markers, as one marker.
- Other styles and types of map, such as satellite.
- A camera that shows all the markers.
- An event when the user moves the map.

## Add it to an app

Follow the steps of [`everyrust_device`](../everyrust_device/README.md#add-it-to-an-app), with these
names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_maps` |
| `apple/project.yml` | `EveryrustMaps`, in `swift/EveryrustMaps` |
| `AppMain.swift` | `import EveryrustMaps`, `MapsPlugin()` |
| Gradle | `:everyrust-maps`, in `android/everyrust-maps` |
| `MainActivity.kt` | `import com.everyrust.maps.MapsPlugin`, `MapsPlugin()` |

**iOS** needs nothing more. MapKit needs no key.

**Android** needs a key of your own for Google Maps:

1. In the [Google Cloud console](https://console.cloud.google.com/google/maps-apis), make a project,
   turn on the "Maps SDK for Android", and make an API key. Restrict it to Android apps, with the
   package name of your app and the SHA-1 of each key that signs it, so that only your app can use
   it. Google counts the maps that the key shows, and asks for a billing account.
2. Give it to the app in `android/app/src/main/AndroidManifest.xml`, in `<application>`:

   ```xml
   <meta-data
       android:name="com.google.android.geo.API_KEY"
       android:value="${mapsApiKey}" />
   ```

   and in `android/app/build.gradle.kts`, in `defaultConfig`, so that the key is not in the
   repository:

   ```kotlin
   manifestPlaceholders["mapsApiKey"] = providers.gradleProperty("MAPS_API_KEY").getOrElse("")
   ```

   Then put `MAPS_API_KEY=...` in `~/.gradle/gradle.properties`, or give `-PMAPS_API_KEY=...` to
   Gradle. **Without the `meta-data`, the app stops** when it shows a map. With a wrong or empty
   key, the map stays empty, and the log of Google Maps says why.

The Android part brings Google Play services into the app, and Google Maps needs them on the
phone. Without them, such as on some phones from China or with another system, Google Play services
shows its own message in place of the map. Emulators need a system image "with Google APIs".

**A browser** needs only the first step, and no key.

[`examples/tea-shop`](../examples/tea-shop) shows where each tea grows.

To write a plugin of your own, see [Plugins](../docs/plugins.md).
