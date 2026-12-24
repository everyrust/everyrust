# Contributing to Everyrust

Everyrust is at an early stage, so the process is small:

1. Open an issue that describes the bug or the change you want.
2. Keep each pull request to one change, with tests.
3. Before you open it, run:

   ```sh
   cargo fmt --all --check
   cargo clippy --all-targets -- --no-deps -Dclippy::pedantic -Dclippy::nursery -Dwarnings
   cargo test --workspace --all-features
   ```

Contributions are licensed under the [Apache License 2.0](./LICENSE).
