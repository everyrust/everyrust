//! Commands for an app that is on a device already: `install`, `logs`, `screenshot` and
//! `symbolize`.

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};

use crate::{
    app::App,
    arguments::Run,
    device::{self, Device, Kind, adb},
    run::{self, Installed},
    tools::{self, xcrun},
};

/// `everyrust install`: like `run`, but it doesn't open the app.
pub fn install(here: &Path, options: &Run) -> Result<()> {
    let app = App::find(here)?;
    let device = device::choose(options.device.as_deref())?;
    ensure!(device.kind != Kind::Web, "a browser installs nothing");
    let installed = run::install(&app, &device, options.mode)?;
    println!("Installed {} on {}", installed.id, device.name);
    Ok(())
}

/// `everyrust logs`
pub fn logs(here: &Path, wanted: Option<&str>) -> Result<()> {
    let app = App::find(here)?;
    let device = device::choose(wanted)?;
    let id = match device.kind {
        Kind::Web => bail!("the log is in the developer tools of the browser, under Console"),
        kind if kind.is_android() => app.android_id()?,
        _ => app.ios_id()?,
    };
    let installed = Installed { id };
    if device.kind.is_android() {
        return installed.android_log(&app, &device.id);
    }
    // What the Rust code writes goes only to the program that opened the app.
    println!("This opens the app again, because iOS gives its log only from the start.");
    installed.open_with_log(&app, &device)
}

/// `everyrust screenshot`
pub fn screenshot(wanted: Option<&str>, file: Option<&str>) -> Result<()> {
    let device = device::choose(wanted)?;
    let file = if let Some(file) = file {
        PathBuf::from(file)
    } else {
        let time = SystemTime::now().duration_since(UNIX_EPOCH)?;
        PathBuf::from(format!("screenshot-{}.png", time.as_secs()))
    };
    // It could be a picture that the user wants to keep.
    let new =
        File::create_new(&file).with_context(|| format!("could not create {}", file.display()))?;
    if let Err(error) = take(&device, &file, new) {
        let _ = std::fs::remove_file(&file);
        return Err(error);
    }
    println!("Saved {}", file.display());
    Ok(())
}

fn take(device: &Device, file: &Path, new: File) -> Result<()> {
    match device.kind {
        Kind::Simulator => {
            drop(new);
            let screenshot = ["simctl", "io", &device.id, "screenshot"];
            tools::text(xcrun(screenshot).arg(file)).map(|_| ())
        }
        Kind::Emulator | Kind::AndroidPhone => {
            let status = adb(&device.id)?
                .args(["exec-out", "screencap", "-p"])
                .stdin(Stdio::null())
                .stdout(new)
                .status()?;
            ensure!(status.success(), "{} gave no picture", device.name);
            Ok(())
        }
        Kind::Iphone => {
            bail!("press the side button and volume up on the iPhone. Apple has no command for it")
        }
        Kind::Web => bail!("take it in the browser"),
    }
}

/// `everyrust symbolize`: gives the names of the functions in a crash on Android.
pub fn symbolize(here: &Path, file: &str) -> Result<()> {
    let app = App::find(here)?;
    ensure!(
        Path::new(file).extension().is_none_or(|end| end != "ips"),
        "this is a crash from iOS. Open it in Xcode: Window, Organizer, or Devices and Simulators"
    );
    let library = everyrust_dev::library_of(&app.folder)?;
    let symbols = app
        .folder
        .join("android/app/build/cargo/aarch64-linux-android/release");
    ensure!(
        symbols.join(format!("lib{library}.so")).is_file(),
        "this needs the files of the same build that crashed. Use `everyrust build apk` first"
    );
    let ndk = tools::ndk().context("there is no NDK. `everyrust doctor` says more")?;
    let name = if cfg!(windows) {
        "ndk-stack.cmd"
    } else {
        "ndk-stack"
    };
    tools::show(
        Command::new(ndk.join(name))
            .arg("-sym")
            .arg(symbols)
            .args(["-dump", file]),
    )
}
