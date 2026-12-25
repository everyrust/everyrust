# Heavy work in Dart and in Rust

One Flutter app that does the same five jobs in Dart and in Rust. The results are in
[the comparison](../../comparison.md#heavy-work-in-your-own-code).

It is made to be fair to both:

- Both are release builds, compiled to machine code, in the same app and on the same thread.
- Both get the same data, and the app stops if their answers differ.
- They take turns, and change who goes first. Of 14 rounds, the first 3 warm up and don't count.
- The code is what one would normally write, without tricks for speed in either language.

It compares the languages, and not Everyrust with Flutter: it has no code of Everyrust in it.

## Run it

You need Flutter, the Android NDK, and a phone with a cable. In this folder:

```sh
rustup target add aarch64-linux-android
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=<ndk>/toolchains/llvm/prebuilt/<computer>/bin/aarch64-linux-android26-clang
(cd rust && cargo build --release --target aarch64-linux-android)

flutter create --platforms android --project-name heavy_bench /tmp/heavy_bench
libraries=/tmp/heavy_bench/android/app/src/main/jniLibs/arm64-v8a
mkdir -p $libraries
cp rust/target/aarch64-linux-android/release/libheavy.so $libraries
cp main.dart /tmp/heavy_bench/lib/main.dart
cd /tmp/heavy_bench && flutter run --release
```

The app shows the results after about half a minute: the middle time in milliseconds, then the
shortest and the longest. An emulator is no use for this.
