//! Hot reload: the app stays open on a phone, and its Rust code runs on this computer.
//!
//! The renderers only exchange JSON with the Rust code, so it doesn't matter where that runs.
//! [`run`] builds the app as a library for this computer. Each phone or simulator that connects
//! gets its own process with that library. After a change, there is a new process with the new
//! library, which gets everything that happened so far, and then the old one ends.

mod app;
mod server;
mod watch;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

pub use watch::Watcher;

const HELP: &str = "
Run the debug version of the app in an iOS simulator, an Android emulator, or an Android phone
with a cable. If it is open already, start it again. Then change the code and save.
Ctrl+C stops this.
";

/// The app looks for the server here.
pub const PORT: u16 = 7878;

/// The first argument of the process that runs the app. See [`run_app`].
pub const RUN_APP: &str = "__run-app";

/// Build the app around the folder `here`, and serve it until the program is stopped.
///
/// The program has to call [`run_app`] if its first argument is [`RUN_APP`].
///
/// # Errors
///
/// Fails if there is no app, or if the server can't start.
pub fn run(here: &Path) -> Result<()> {
    run_with(here, None, || println!("{HELP}"))
}

/// The same as [`run`]. When apps can connect, it calls `ready` once, on another thread.
///
/// With `key`, other devices in the network can connect too, if they know it. Without, only apps
/// on this computer and on Android devices with a cable can.
///
/// # Errors
///
/// Fails if there is no app, or if the server can't start.
pub fn run_with(
    here: &Path,
    key: Option<&str>,
    ready: impl FnOnce() + Send + 'static,
) -> Result<()> {
    let mut ready = Some(ready);
    let app = Library::find(here)?;
    let mut watcher = Watcher::new(&app.folder);
    // Only after the first build, so that no app waits for it.
    let mut shared = None;
    let mut loaded: Option<PathBuf> = None;
    println!("Building {}", app.name);
    loop {
        let start = Instant::now();
        match app.build(loaded.as_deref()) {
            // Something that is not part of the app changed, such as a picture in its folder.
            Ok(None) => {}
            Ok(Some(library)) => {
                loaded = Some(library.clone());
                let seconds = start.elapsed().as_secs_f32();
                println!("Built in {seconds:.1} s");
                match &shared {
                    None => {
                        shared = Some(server::start(&app.name, PORT, key, library)?);
                        thread::spawn(connect_android);
                        if let Some(ready) = ready.take() {
                            thread::spawn(ready);
                        }
                    }
                    Some(shared) => server::Shared::publish(shared, library),
                }
            }
            // Cargo has said what is wrong. The app goes on with the old code.
            Err(error) => println!("{error:#}. Waiting for a change"),
        }
        watcher.wait();
    }
}

/// Run the app from the library `library`, for the server at `port`.
///
/// # Errors
///
/// Fails if the library can't be loaded, or if the connection breaks.
pub fn run_app(library: &str, port: &str) -> Result<()> {
    app::serve(Path::new(library), port.parse()?)
}

/// The name of the Rust library of the app around the folder `here`.
///
/// # Errors
///
/// Fails if there is no app.
pub fn library_of(here: &Path) -> Result<String> {
    Ok(Library::find(here)?.name)
}

/// The crate that calls `export_app!`.
struct Library {
    folder: PathBuf,
    manifest: PathBuf,
    name: String,
}

impl Library {
    fn find(here: &Path) -> Result<Self> {
        let here = here.canonicalize()?;
        // An app has a folder `web`, next to `shared` or in the crate itself.
        let folder = here
            .ancestors()
            .find(|folder| folder.join("web/Cargo.toml").is_file())
            .context("this is not the folder of an app")?;
        let shared = folder.join("shared/Cargo.toml");
        let manifest = if shared.is_file() {
            shared
        } else {
            folder.join("Cargo.toml")
        };
        let output = cargo()
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .arg("--manifest-path")
            .arg(&manifest)
            .output()
            .context("could not start cargo")?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: Value = serde_json::from_slice(&output.stdout)?;
        let name = library_name(&metadata, &manifest)
            .with_context(|| format!("there is no library in {}", manifest.display()))?;
        Ok(Self {
            folder: folder.into(),
            manifest,
            name,
        })
    }

    /// Build it, and return a copy. A library that is in use can't be loaded again from the
    /// same place.
    ///
    /// Gives nothing if it is the same as `loaded`, the copy from before.
    fn build(&self, loaded: Option<&Path>) -> Result<Option<PathBuf>> {
        let target = self.folder.join("target").join("everyrust-dev");
        let status = cargo()
            .args(["rustc", "--lib", "--crate-type", "cdylib"])
            // The app should not feel slow, and still be built in a moment. What it uses is
            // built only once.
            .args(["--config", "profile.dev.opt-level=1"])
            .args(["--config", r#"profile.dev.package."*".opt-level=2"#])
            .args(["--config", r#"profile.dev.debug="line-tables-only""#])
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(&self.manifest)
            .arg("--target-dir")
            .arg(&target)
            .env(
                "APP_ENV",
                env::var_os("APP_ENV").unwrap_or_else(|| "debug".into()),
            )
            .status()
            .context("could not start cargo")?;
        ensure!(status.success(), "the app did not compile");

        let file = format!(
            "{}{}{}",
            env::consts::DLL_PREFIX,
            self.name,
            env::consts::DLL_SUFFIX
        );
        let library = target.join("debug").join(&file);
        if let Some(loaded) = loaded
            && fs::read(loaded).ok() == Some(fs::read(&library)?)
        {
            return Ok(None);
        }
        let copies = target.join("loaded");
        fs::create_dir_all(&copies)?;
        for old in fs::read_dir(&copies)?.filter_map(Result::ok) {
            // Processes that have it open keep it.
            let _ = fs::remove_file(old.path());
        }
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        let copy = copies.join(format!("{}-{file}", time.as_millis()));
        fs::copy(&library, &copy).with_context(|| format!("cargo made no {file}"))?;
        Ok(Some(copy))
    }
}

fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn library_name(metadata: &Value, manifest: &Path) -> Option<String> {
    let packages = metadata["packages"].as_array()?;
    let package = packages
        .iter()
        .find(|package| package["manifest_path"].as_str().map(Path::new) == Some(manifest))?;
    let targets = package["targets"].as_array()?;
    let is_library = |target: &&Value| {
        let kinds = target["kind"].as_array();
        kinds.is_some_and(|kinds| kinds.iter().any(|kind| kind.as_str() != Some("bin")))
            && target["src_path"]
                .as_str()
                .is_some_and(|path| path.ends_with("lib.rs"))
    };
    let library = targets.iter().find(is_library)?;
    Some(library["name"].as_str()?.replace('-', "_"))
}

/// Let emulators and phones with a cable reach this computer as `127.0.0.1`.
fn connect_android() {
    let Ok(adb) = adb() else { return };
    let mut connected: Vec<String> = Vec::new();
    loop {
        let output = Command::new(&adb).arg("devices").output();
        let output = output.map(|output| output.stdout).unwrap_or_default();
        let devices: Vec<String> = String::from_utf8_lossy(&output)
            .lines()
            .filter_map(|line| line.strip_suffix("\tdevice"))
            .map(Into::into)
            .collect();
        for device in devices.iter().filter(|device| !connected.contains(device)) {
            // The terminal says when an app connects, so an error here needs no words.
            let _ = connect(device);
        }
        connected = devices;
        thread::sleep(Duration::from_secs(3));
    }
}

/// Lets the Android device with the id `device` reach the server on this computer.
///
/// # Errors
///
/// Fails if there is no Android SDK, or if the device doesn't answer.
pub fn connect(device: &str) -> Result<()> {
    let port = format!("tcp:{PORT}");
    let output = Command::new(adb()?)
        .args(["-s", device, "reverse", &port, &port])
        .output()?;
    let error = String::from_utf8_lossy(&output.stderr);
    ensure!(output.status.success(), "{}", error.trim());
    Ok(())
}

/// The program that talks to Android devices.
///
/// # Errors
///
/// Fails if there is no Android SDK.
pub fn adb() -> Result<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let folders = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .chain([home.join("Library/Android/sdk"), home.join("Android/Sdk")]);
    let name = format!("adb{}", env::consts::EXE_SUFFIX);
    for folder in folders {
        let adb = folder.join("platform-tools").join(&name);
        if adb.is_file() {
            return Ok(adb);
        }
    }
    bail!("there is no Android SDK")
}
