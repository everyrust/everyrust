# Everyrust Files

A plugin that lets the user open and save files, with the platform's own screens. It needs no
permission, because the app gets only the files that the user picks.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| `PickFiles` | `UIDocumentPickerViewController` | Storage Access Framework | File field |
| `SaveFile` | `UIDocumentPickerViewController` | Storage Access Framework | Download |

On iOS and Android, the user sees also the files of services such as iCloud Drive and Google
Drive, if their apps are there.

```rust,ignore
use everyrust_files::{PickFiles, SaveFile};

// In `update`:
PickFiles::one().only(["text/csv"]).request().then_send(Event::Picked)
SaveFile::new("teas.csv", text).request().then_send(Event::Saved)
```

## Open files

The answer is a `Vec<PickedFile>`, which is empty if the user closes the screen. Each file has a
`name()`, a `size()` and maybe a `kind()`, such as `text/csv`. Then read it:

```rust,ignore
Event::Picked(Ok(files)) => match files.first() {
    Some(file) if file.size() < 1_000_000 => return file.read().then_send(Event::FileRead),
    ...
}
```

- **It is a copy,** and it is gone when the app starts again. A change of it does not change the
  file of the user.
- **Look at the size first.** `read()` needs memory for the whole file, and more while it comes
  from the platform. There is no way yet to read a part of it.
- **Check what is in it.** `only` helps the user to find the right file, but it is not a promise:
  the platforms look only at the name. iOS shows all files if it doesn't know one of the types.

## Save a file

The answer is `true`, or `false` if the user closes the screen. The user chooses the place, and can
change the name. A browser downloads the file, and says nothing about it, so the answer there is
always `true`.

For photos, use [`everyrust_photos`](../everyrust_photos). For data that only your app needs, use
`Storage` or `Database` of [`everyrust_ui`](../everyrust_ui).

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| | |
| --- | --- |
| `Cargo.toml` | `everyrust_files` |
| `apple/project.yml` | `EveryrustFiles`, in `swift/EveryrustFiles` |
| `AppMain.swift` | `import EveryrustFiles`, `FilesPlugin()` |
| Gradle | `:everyrust-files`, in `android/everyrust-files` |
| `MainActivity.kt` | `import com.everyrust.files.FilesPlugin`, `FilesPlugin()` |

[`examples/tea-shop`](../examples/tea-shop) uses it to save the orders and to open them on another
device.
