#!/usr/bin/env bash
# For `everyrust run --wifi`: the debug app opens the link of the code that you scan, and may use
# the local network. An app for users has nothing of this.
set -euo pipefail
[ "$CONFIGURATION" = Debug ] || exit 0

info="$TARGET_BUILD_DIR/$INFOPLIST_PATH"
scheme="everyrust-dev.$PRODUCT_BUNDLE_IDENTIFIER"
# Xcode doesn't make the file again in each build.
if grep -qF "$scheme" <(plutil -convert xml1 -o - "$info"); then exit 0; fi

plutil -extract CFBundleURLTypes xml1 -o /dev/null "$info" 2>/dev/null ||
    plutil -insert CFBundleURLTypes -array "$info"
plutil -insert CFBundleURLTypes.0 -json \
    "{\"CFBundleURLName\": \"Everyrust\", \"CFBundleURLSchemes\": [\"$scheme\"]}" "$info"
plutil -extract NSLocalNetworkUsageDescription raw -o /dev/null "$info" 2>/dev/null ||
    plutil -insert NSLocalNetworkUsageDescription -string \
        "To load the app from your computer while you develop it." "$info"
