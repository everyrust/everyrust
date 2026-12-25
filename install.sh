#!/bin/sh
# Installs the command `everyrust` on macOS and Linux:
#
#   curl -fsSL https://raw.githubusercontent.com/everyrust/everyrust/main/install.sh | sh
#
# Settings, as environment variables:
#   EVERYRUST_VERSION      a release, such as v0.0.1. The default is the newest one.
#   EVERYRUST_INSTALL_DIR  the folder for the command. The default is the one of Cargo, which is
#                          already in the PATH of people who have Rust, or ~/.local/bin.
#   EVERYRUST_URL          where the files are, to try a build that is not released.

set -eu

fail() {
    echo "everyrust: $1" >&2
    exit 1
}

target() {
    system=$(uname -s)
    machine=$(uname -m)
    case "$system" in
        Darwin)
            # A terminal that runs under Rosetta says x86_64 on an Apple chip too.
            if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
                machine=arm64
            fi
            system=apple-darwin
            ;;
        Linux) system=unknown-linux-gnu ;;
        *) fail "there is no download for $system" ;;
    esac
    case "$machine" in
        arm64 | aarch64) machine=aarch64 ;;
        x86_64 | amd64) machine=x86_64 ;;
        *) fail "there is no download for the processor $machine" ;;
    esac
    echo "$machine-$system"
}

checksum() {
    if command -v sha256sum >/dev/null; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi | cut -d ' ' -f 1
}

# Everything is in a function, so that nothing runs if only a part of this file arrives.
main() {
    for tool in curl tar; do
        command -v "$tool" >/dev/null || fail "this needs $tool"
    done

    releases=https://github.com/everyrust/everyrust/releases
    if [ -n "${EVERYRUST_URL:-}" ]; then
        url=$EVERYRUST_URL
    elif [ -n "${EVERYRUST_VERSION:-}" ]; then
        url=$releases/download/$EVERYRUST_VERSION
    else
        url=$releases/latest/download
    fi

    if [ -n "${EVERYRUST_INSTALL_DIR:-}" ]; then
        folder=$EVERYRUST_INSTALL_DIR
    elif [ -d "${CARGO_HOME:-$HOME/.cargo}/bin" ]; then
        folder=${CARGO_HOME:-$HOME/.cargo}/bin
    else
        folder=$HOME/.local/bin
    fi

    target=$(target)
    file=everyrust-$target.tar.gz
    temporary=$(mktemp -d)
    trap 'rm -rf "$temporary"' EXIT

    echo "Downloading $file"
    curl -fsSL --retry 3 -o "$temporary/$file" "$url/$file" ||
        fail "could not download $url/$file"
    curl -fsSL --retry 3 -o "$temporary/SHA256SUMS" "$url/SHA256SUMS" ||
        fail "could not download $url/SHA256SUMS"

    expected=$(awk -v file="$file" '$2 == file { print $1 }' "$temporary/SHA256SUMS")
    [ -n "$expected" ] || fail "SHA256SUMS has no line for $file"
    [ "$(checksum "$temporary/$file")" = "$expected" ] ||
        fail "the download is damaged, so nothing was installed. Try again"

    tar -xzf "$temporary/$file" -C "$temporary" everyrust
    mkdir -p "$folder"
    # First next to the old one, so that there is never half a command.
    cp "$temporary/everyrust" "$folder/.everyrust-new"
    chmod 755 "$folder/.everyrust-new"
    mv -f "$folder/.everyrust-new" "$folder/everyrust"
    version=$("$folder/everyrust" --version) || fail "the command does not start on this system"
    echo "Installed $version in $folder"

    case ":$PATH:" in
        *":$folder:"*) ;;
        *)
            echo
            echo "Your terminal does not look for commands there yet. Add this line to your"
            echo "~/.zshrc or ~/.bashrc, and open a new terminal:"
            echo "  export PATH=\"$folder:\$PATH\""
            ;;
    esac
    if ! command -v cargo >/dev/null; then
        echo
        echo "Apps need Rust. Install it from https://rustup.rs"
    fi
    echo
    echo "Create an app:"
    echo "  everyrust new my-app"
}

main
