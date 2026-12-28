# How Everyrust works

Your Rust code is never turned into Swift or Kotlin. It runs as Rust inside the app, and describes
the screen as data. A renderer that is already written in Swift, Kotlin or Rust for the web turns
that description into the platform's own controls.

![A tap on a native button goes to Rust as an event. Rust finds the handler, runs update and view, and compares the trees. One patch goes back, and one native text changes.](./images/architecture-tap.svg)

This is one tap, much slower than in an app:

1. The user taps the native button, which is node 4 of the tree.
2. The renderer tells Rust: node 4 was pressed.
3. Rust finds the event of that button, `Event::AddPressed`.
4. `update` changes the model.
5. `view` describes the whole screen again.
6. Rust compares it with the last description. One text is different.
7. The renderer gets one patch, and changes that text.

## Your app

An app implements the trait `App` from [`everyrust_core`](../everyrust_core):

| Part     | What it is                                             |
| -------- | ------------------------------------------------------ |
| `Model`  | Everything that the app knows, in one place            |
| `Event`  | Everything that can happen                             |
| `update` | Changes the model, and can ask for work such as HTTP   |
| `view`   | Describes the screen for a model, as a tree of nodes   |

`update` doesn't do HTTP or storage itself. It returns a `Command` that asks for it, so a test of
an app needs no phone and no server.

## The tree

`Button::new("Add", Event::AddPressed)` becomes a `Node`. It has:

- **A widget:** plain data, such as the label. The renderer gets it.
- **A handler:** makes your event. It stays in Rust, and the renderer never sees it.
- **Children**, for a widget that has others in it.
- **A key**, for a row of a list. With it, the row can move instead of being made again.

A widget says what something means, such as `title()`, and not that it is bold and has 28 points.
The platform decides the look, the motion and what a screen reader says.

## Only what changed is updated

![Rust builds five nodes and compares them with the last five. Four are the same, so one patch is sent and one native text changes.](./images/architecture-diff.svg)

There are two trees, and they behave differently:

- **The description in Rust** is made again as a whole after each event. It is only data, and
  nothing is drawn.
- **The native screen** stays. It gets only the differences, so a control that didn't change is not
  touched. It keeps its scroll position, its focus and a running animation.

| Patch    | What it does                                             |
| -------- | -------------------------------------------------------- |
| `root`   | Replaces everything. This is the first screen            |
| `update` | Changes what a node shows. Its children stay             |
| `insert` | Adds a node                                              |
| `move`   | Moves a node, such as a row of a sorted list             |
| `remove` | Removes a node and everything in it                      |

Each node on screen has a number, which is never used again for another node. A new child continues
an old one if both have the same key, or without keys, if they are the same kind of widget and in
the same order. If rows change their order, as few of them as possible move.

On iOS and Android, each node is an object that SwiftUI or Compose observes, so they draw again only
the views that read what changed. The platform can still move the views around it, for example if a
text becomes longer.

**If you know Flutter:** `view` is like `build`, and nodes are like its widgets, which are cheap to
make again. The numbered nodes on screen are like its elements. There are two differences:

- Flutter builds again from the widget whose state changed. Everyrust has one model, and always
  builds the whole description. For a very large screen, this is more work.
- Flutter draws the pixels itself. In Everyrust, the platform's own controls are changed.

## The bridge

`export_app!` makes the functions that the native side calls:

| Function   | When                                                   |
| ---------- | ------------------------------------------------------ |
| `start`    | The app opens. The reply has the whole screen          |
| `dispatch` | The user did something                                 |
| `resolve`  | Work that Rust asked for is done                       |

On iOS and Android, both directions are JSON. The tap from above:

```json
{ "node": 4, "action": { "type": "press" } }
```

And the reply:

```json
{
  "patches": [
    {
      "op": "update",
      "id": 3,
      "widget": { "type": "text", "value": "Count: 1", "style": "title" },
      "fill": false
    }
  ],
  "effects": [],
  "error": null
}
```

| Platform | How Rust is in the app                  | How it is called                |
| -------- | --------------------------------------- | ------------------------------- |
| iOS      | A static library                        | C functions                     |
| Android  | A shared library, `.so`                 | JNI functions                   |
| Web      | WebAssembly, together with the renderer | Directly in Rust, without JSON  |

The call waits for the reply, so a text field never shows something that the app has not seen. It
also means that slow code in `update` or `view` stops the screen for that time.

A process has one instance of the app. If the user taps a row that was removed a moment ago, Rust
answers with an `error`. It goes to the log, and the app continues.

## The renderers

| In Rust     | iOS                      | Android                   | Web          |
| ----------- | ------------------------ | ------------------------- | ------------ |
| `Button`    | SwiftUI's `Button`       | Material 3 button         | `<button>`   |
| `Section`   | `DisclosureGroup`        | `Card` with `ListItem`s   | `<details>`  |
| `Message`   | A bar above the tabs, from iOS 26.1 | Snackbar       | HTML element |

The renderers for iOS and Android have the same two parts:

- `Engine` keeps the nodes, applies the patches and sends the events.
- `NodeView` has the native control for each widget.

The renderer for the web is written in Rust. It changes the elements of the page itself.

## Work outside of Rust

![Rust asks for a request with a number. The native side asks the server while the screen still works. The answer comes back with the same number, becomes an event, and the list appears.](./images/architecture-effect.svg)

1. `update` returns a `Command`, for example for an HTTP request.
2. Rust gives the request a number, and sends it as an effect in the reply.
3. The platform does the work, and the screen still works meanwhile: `URLSession` on iOS, OkHttp on
   Android and `fetch` in a browser.
4. The native side calls `resolve` with the number and the result.
5. Rust makes your event from it, and `update` runs again.

HTTP, storage, secure storage, the database, the clock and short messages work this way. For
everything else there are [plugins](./plugins.md), which go through the same two calls. A plugin can
also have a native view of its own.

The platform also tells the app about things that it didn't ask for: the width of the window, if
the user sees the app, if there is a network, links that open the app, and time for
[work in the background](../everyrust_background). For that work, the platform can start the app
without a window, and Rust runs as usual, with a tree that nobody sees.

## While you develop

Xcode, Gradle and [`everyrust_web`](../everyrust_web) run `cargo`, and put the result in the app.
`everyrust run` starts the right one of them, installs the app and opens it.

After that, the app on the simulator or phone still draws everything, but its Rust code
runs on your computer. New code gets all earlier events and answers again, so the app stays where it
was. [More about hot reload](../everyrust_cli/README.md#hot-reload).

The tests in Rust, Swift and Kotlin read the same JSON files, so a change in one language that the
others don't understand makes a test fail.

## What this design costs

- A new built-in widget needs code in three renderers.
- `view` makes the whole description after each event.
- There is no custom drawing, and there are no animations that you control.
- On the web, the page is empty until the WebAssembly is loaded.

The UI guide has [all limits](../everyrust_ui/README.md#limits).

## Where to read the code

1. [`node.rs`](../everyrust_ui/src/node.rs): the widgets and the tree
2. [`diff.rs`](../everyrust_ui/src/diff.rs): the comparison and the patches
3. [`runtime.rs`](../everyrust_ui/src/runtime.rs): from an action to an event
4. [`ffi.rs`](../everyrust_ui/src/ffi.rs): the bridge
5. [`Engine.swift`](../swift/EveryrustUI/Sources/EveryrustUI/Engine.swift),
   [`Engine.kt`](../android/everyrust-ui/src/main/kotlin/com/everyrust/ui/Engine.kt) and
   [`web/mod.rs`](../everyrust_ui/src/web/mod.rs): the native side
