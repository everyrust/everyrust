# The `everyrust` command

Creates an app that runs on iOS, Android and the web:

```sh
cargo install --path everyrust_cli
everyrust new my-app --id bt.example.myapp
```

You can also run it without installing it: `cargo run -p everyrust_cli -- new ../my-app`.

The app is a small counter that saves its number, with one test. The files for each
platform come from [`examples/notes-native`](../examples/notes-native), and the rest from
[`template`](./template).

An app uses the copy of Everyrust that this command was built from, through a relative path.
