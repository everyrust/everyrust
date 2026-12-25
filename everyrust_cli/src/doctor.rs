//! `everyrust doctor`: is everything there to build for each platform?

use std::{path::Path, process::Command};

use crate::{
    device,
    tools::{self, NDK},
};

/// The one in `build.gradle.kts` of an app.
const ANDROID: &str = "36";

struct Check {
    what: &'static str,
    is_good: bool,
    /// What to do if it is missing.
    fix: String,
}

fn check(what: &'static str, is_good: bool, fix: impl Into<String>) -> Check {
    Check {
        what,
        is_good,
        fix: fix.into(),
    }
}

pub fn run(here: &Path) {
    // In the folder of an app, its `rust-toolchain.toml` chooses the version.
    let targets = tools::text(
        Command::new("rustup")
            .args(["target", "list", "--installed"])
            .current_dir(here),
    );
    let rust = tools::text(Command::new("cargo").arg("--version")).is_ok();
    let targets = targets.unwrap_or_default();
    let target = |name: &'static str| {
        let is_there = targets.lines().any(|line| line.trim() == name);
        check(name, is_there, format!("rustup target add {name}"))
    };

    show("Rust", &[check("cargo", rust, "https://rustup.rs")]);
    show("Web", &[target("wasm32-unknown-unknown")]);

    if cfg!(target_os = "macos") {
        let xcode = tools::text(Command::new("xcodebuild").arg("-version")).is_ok();
        let simulator = tools::text(&mut tools::xcrun(["simctl", "list", "runtimes"]));
        let simulator = simulator.is_ok_and(|list| list.contains("iOS"));
        show(
            "iOS",
            &[
                check(
                    "Xcode",
                    xcode,
                    "install it from the App Store, and open it once",
                ),
                check("a simulator", simulator, "xcodebuild -downloadPlatform iOS"),
                check(
                    "xcodegen",
                    tools::exists("xcodegen"),
                    "brew install xcodegen",
                ),
                target("aarch64-apple-ios"),
                target("aarch64-apple-ios-sim"),
            ],
        );
    } else {
        println!("iOS\n  - Only on macOS\n");
    }

    let sdk = tools::android_sdk();
    let has = |path: String| sdk.as_ref().is_some_and(|sdk| sdk.join(path).is_dir());
    let manager = "Android Studio: Settings, Android SDK, or `sdkmanager";
    show(
        "Android",
        &[
            check(
                "the Android SDK",
                sdk.is_some(),
                "install Android Studio, or set ANDROID_HOME",
            ),
            check(
                "Android 16 in the SDK",
                has(format!("platforms/android-{ANDROID}")),
                format!("{manager} \"platforms;android-{ANDROID}\"`"),
            ),
            check(
                "the NDK",
                has(format!("ndk/{NDK}")),
                format!("{manager} \"ndk;{NDK}\"`"),
            ),
            check(
                "Java 21 or newer",
                tools::java_home().is_some(),
                "install JDK 21, or Android Studio, which has it",
            ),
            target("aarch64-linux-android"),
        ],
    );

    let found = device::find();
    println!("Devices");
    for device in found.running() {
        println!("  ✓ {}", device.name);
    }
    for note in &found.notes {
        println!("  - {note}");
    }
}

fn show(platform: &str, checks: &[Check]) {
    println!("{platform}");
    for check in checks {
        if check.is_good {
            println!("  ✓ {}", check.what);
        } else {
            println!("  ✗ {}: {}", check.what, check.fix);
        }
    }
    println!();
}
