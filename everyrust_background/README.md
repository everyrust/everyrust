# Everyrust Background

A plugin for work that the app does while it is not on screen, such as sending what waits in the
outbox of [`everyrust_sync`](../everyrust_sync). The system decides when the app gets time, and
starts it without a window if it has to. Nothing is drawn.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Uses | BackgroundTasks, `BGAppRefreshTask` and `BGProcessingTask` | WorkManager, `CoroutineWorker` | Nothing: `PluginError::Unavailable` |
| Time for each run | About 30 seconds, or minutes while charging | 10 minutes | |
| Shortest interval | The system learns when the user opens the app | 15 minutes | |

```rust,ignore
use std::time::Duration;

use everyrust_background::{FinishTask, ScheduleTask};
use everyrust_ui::BackgroundTime::{Ended, Started};

everyrust_ui::export_app!(Shop, start = Event::Started, background = Event::Background);

// In `update`, at each start of the app:
Event::Started => ScheduleTask::every("refresh", Duration::from_secs(60 * 60))
    .needs_network()
    .request()
    .then_send(Event::Scheduled),

// When the system gives the app time:
Event::Background(Started(name)) if name == "refresh" => load_news().then_send(Event::NewsLoaded),
Event::NewsLoaded(_) => FinishTask::new("refresh").request().then_send(Event::Finished),
// When the time is over before that:
Event::Background(Ended(_)) => model.loading = false,
```

1. **Give the work a name** and plan it with `ScheduleTask`: `every` an interval, or `once` after a
   time. Add `needs_network()` or `needs_charging()`. Asking again replaces what was planned for
   the name, so ask at each start of the app.
2. **When the system gives the app time,** the app gets the `background` event of `export_app!`,
   with `BackgroundTime::Started` and the name. If the Rust code is not running yet, it starts
   first, without a window, and the app gets its `start` event and `Phase::Background` before
   that.
3. **Do the work, and say `FinishTask`** with the name as soon as it is done, also if it failed
   (`FinishTask::new(name).failed()`). The platform waits for it, and stops the app soon after.
4. **If the time is over first,** the app gets `BackgroundTime::Ended` with the name. Stop the
   work then. The run has failed, and a `FinishTask` after that does nothing.
5. **`CancelTask`** removes a name, for example when the user signs out.

## What to know

- **The system decides when.** A run is never earlier than asked, and often much later. iOS gives
  time to the apps that the user opens often, at the times when they open them, and gives none
  after the user swiped the app away in the app switcher, or turned off "Background App Refresh".
  Android waits for a good moment for the battery, and runs nothing after "Force stop" until the
  user opens the app again. So never use it for something that must happen at a time, such as a
  reminder: that is [`everyrust_notifications`](../everyrust_notifications).
- **The time is short.** When it is over, the app gets `BackgroundTime::Ended`, and the platform
  ends the run as failed right away, without waiting for the app. iOS also ends the app soon
  after. So keep the work safe to stop at any point and to do again, as the outbox of
  `everyrust_sync` is, and do the important part first.
- **It is the same app.** If the app is open, or still in memory, the event goes to it, with its
  model. Otherwise the Rust code starts now, without a window, and the model is empty: load what
  the work needs from storage or the database.
- **The Rust code starts only when it is needed:** when the UI opens, or when the system gives
  the app time for this work. A process that the system started for something else, such as a
  notification, does not start it. If the UI opens while the work runs, it shows the same app.
- **`start` comes once, also without a window.** The app gets its `start` event whenever the
  Rust code starts, also for a run in the background, so that it can load its state. Nothing
  is on screen then, so don't ask the user anything in `start`. Right after `start`, the `phase`
  event of `export_app!` says `Phase::Background`, and `Phase::Foreground` comes when the user
  opens the app.
- **A name is one work.** Two runs of the same name never overlap.
- **`needs_network()` on iOS** counts only together with `needs_charging()`. A short refresh has no
  such condition there, so a request can fail without a network, and the work then waits for the
  next time.
- **`needs_charging()`** is for long work, such as cleaning up a database. iOS then gives several
  minutes instead of about 30 seconds, but mostly at night.
- **`FinishTask::new(name).failed()`** differs on the platforms. Android tries work that is
  planned `once` again later, with the backoff of WorkManager, at first after 30 seconds and then
  twice as long each time. Work that repeats waits for its next interval. iOS never tries again,
  because the system decides when the app gets time, and it can give the app less time after
  that. Plan it again yourself if it has to happen.
- **The iOS simulator** has no background work, so `ScheduleTask` answers
  `PluginError::Unavailable` there. Try it on a device, with the debugger:
  `e -l objc -- (void)[[BGTaskScheduler sharedScheduler] _simulateLaunchForTaskWithIdentifier:@"com.example.app.refresh"]`
  while the app is paused.
- **On Android,** `adb shell cmd jobscheduler run -f com.example.app 1` runs the work now. The
  number is the job id, which `adb shell dumpsys jobscheduler` shows.

### Browsers

`ScheduleTask` answers `PluginError::Unavailable`, and `CancelTask` and `FinishTask` do nothing.

Browsers can run work in the background only in a service worker, with Periodic Background Sync.
Only Chromium has it, only for an installed app, and only after the user used the site for some
time. The Rust code of an Everyrust app runs in the page, together with its renderer, so a service
worker can't run it. That needs a second build of the app without the page, with its own effects,
and with another model than the page has. It comes [later](#not-yet).

## With `everyrust_sync`

The outbox keeps what waits in the database, so a run in the background can send it, also after a
restart. [`examples/offline-shop`](../examples/offline-shop) does it:

```rust,ignore
pub const SEND_BILLS: &str = "send-bills";

everyrust_ui::export_app!(Shop, start = Event::Started, background = Event::Background);

// In `update`:
Event::Started => return load(model)
    .and(send(model))
    .and(
        ScheduleTask::every(SEND_BILLS, Duration::from_secs(60 * 60))
            .needs_network()
            .request()
            .then_send(Event::BackgroundAnswered),
    ),
Event::Background(BackgroundTime::Started(name)) => {
    model.background = Some(name);
    return send(model);
}
// The bills that were not sent yet stay in the outbox for the next time.
Event::Background(BackgroundTime::Ended(_)) => model.background = None,
Event::Synced(report) => {
    let done = model.background.take().map(|name| finish(name, &report));
    model.stopped = report.stopped;
    return load(model).and(Command::all(done));
}

/// The bills that could not be sent wait for the next time.
fn finish(name: String, report: &Report) -> Command<UiEffect, Event> {
    let done = FinishTask::new(name);
    let done = if report.stopped.is_none() { done } else { done.failed() };
    done.request().then_send(Event::BackgroundAnswered)
}
```

`Sender::send` starts no second run next to the first, and the first one gives `Synced`, so the
work also finishes if a send was already running. The server must take a job twice without doing
it twice, as the [README of `everyrust_sync`](../everyrust_sync/README.md#what-the-server-has-to-do)
says: iOS can stop the app after the server got a job, and before the app heard the answer.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_background` |
| `apple/project.yml` | `EveryrustBackground`, in `swift/EveryrustBackground` |
| `AppMain.swift` | `import EveryrustBackground`, `BackgroundPlugin()` |
| Gradle | `:everyrust-background`, in `android/everyrust-background` |
| `MainActivity.kt` | `import com.everyrust.background.BackgroundPlugin`, `BackgroundPlugin()` |

The system can start the app without a window, so each platform needs a little more.

**The Rust code** needs the event:

```rust,ignore
everyrust_ui::export_app!(Shop, start = Event::Started, background = Event::Background);
```

**iOS** wants to know before the app has launched what it can do in the background. Make the
plugins in a property of your `App`, and give them to `EveryrustApp.prepare` in its `init`, so
that the plugin can start the Rust app without a window. Nothing starts there yet:

```swift
import EveryrustBackground
import EveryrustHost
import EveryrustUI

@main
struct AppMain: App {
    private let plugins: [any Plugin] = [BackgroundPlugin()]

    init() {
        EveryrustApp.prepare(plugins: plugins)
    }

    var body: some Scene {
        WindowGroup { EveryrustApp(plugins: plugins) }
    }
}
```

In `Info.plist`, list each name after the bundle id, and turn on the background modes. Xcode shows
them as the capability "Background Modes", with "Background fetch" for a short refresh and
"Background processing" for `needs_charging()`:

```xml
<key>BGTaskSchedulerPermittedIdentifiers</key>
<array>
    <string>$(PRODUCT_BUNDLE_IDENTIFIER).refresh</string>
</array>
<key>UIBackgroundModes</key>
<array>
    <string>fetch</string>
    <string>processing</string>
</array>
```

A name that is not in the list answers `PluginError::Unavailable`, and the log says what to add.

**Android** starts the app without its activity, so say in an `Application` which Rust app the
worker starts, with the same library and plugins as `EveryrustApp`. Nothing starts there yet:

```kotlin
import android.app.Application
import com.everyrust.background.BackgroundPlugin
import com.everyrust.ui.prepareEveryrust

class MyApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        prepareEveryrust("my_app", listOf(BackgroundPlugin()))
    }
}
```

and name it in `AndroidManifest.xml`:

```xml
<application android:name=".MyApplication" …>
```

The Rust app then starts when the worker runs, or when the activity opens, and both use the same
one.

## Not yet

Each of these is a feature of its own, for later:

- **Exact times.** Neither platform promises a time for this kind of work. For a reminder,
  there is `everyrust_notifications`. Work at an exact time needs alarms, which Android allows only
  to some apps, and iOS not at all.
- **Long uploads and downloads,** such as a video: a background `URLSession` on iOS, and on Android
  a long-running worker with a notification, or a foreground service. Both go on while the app is
  stopped, and so need a way to give the result to the app later.
- **Work that a push message starts,** such as fetching new messages when the server says so: a
  silent notification on iOS, and a data message of Firebase on Android, with
  [`everyrust_push`](../everyrust_push).
- **Browsers:** a service worker with Periodic Background Sync, which needs a second build of the
  app without the page.
- **The state of a run,** such as when it ran last, for a screen that shows it.
