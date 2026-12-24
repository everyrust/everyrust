#!/usr/bin/env bash
# Builds the Rust library for the platform that Xcode is building for.
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

case "$PLATFORM_NAME" in
iphonesimulator) target=aarch64-apple-ios-sim ;;
iphoneos) target=aarch64-apple-ios ;;
*) echo "error: unsupported platform $PLATFORM_NAME" && exit 1 ;;
esac

# The app can read it with `option_env!`.
case "$CONFIGURATION" in
Debug) export APP_ENV=debug ;;
Profile) export APP_ENV=profile ;;
*) export APP_ENV=production ;;
esac

# Rust is optimised in debug builds too, because long lists are slow without it.
# SDKROOT points at iOS, which breaks the build scripts that run on the Mac.
env -u SDKROOT cargo rustc --release --lib --crate-type staticlib --target "$target" \
    --manifest-path "$SRCROOT/../shared/Cargo.toml" --target-dir "$DERIVED_FILE_DIR/cargo"

mkdir -p "$BUILT_PRODUCTS_DIR/rust"
cp "$DERIVED_FILE_DIR/cargo/$target/release/libnotes_native.a" "$BUILT_PRODUCTS_DIR/rust/"
