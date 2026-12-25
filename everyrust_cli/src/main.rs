//! The command `everyrust`.

mod app;
mod arguments;
mod build;
mod device;
mod doctor;
mod framework;
mod kit;
mod name;
mod network;
mod project;
mod run;
mod session;
mod setup;
mod tools;

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use arguments::{Build, Run};
use name::Names;

const HELP: &str = "\
Makes apps for iOS, Android and the web.

everyrust new <folder> [--id <id>] [--path <everyrust>]
  Creates an app.

  <folder>   A new folder. Its name is the name of the app, such as my-app.
  --id <id>  The app's id in the app stores, such as bt.example.myapp.
             The default is com.example and the name.
  --path <everyrust>
             Uses your own clone of Everyrust, and not a copy in the app. It is for work on
             Everyrust itself.

everyrust add [<widget>]
  Copies a widget into the ui folder of your app. The code is yours to change.
  Without a name, it says which widgets there are.

everyrust run [-d <device>] [--profile | --release] [--no-hot-reload] [--port <port>]
  Builds the app, and opens it on a simulator, an emulator, a phone or in the browser.
  After you save a file, the open app has the new code.

  -d <device>  ios, android or web, or an id or name from `everyrust devices`. A simulator or
               emulator that is stopped is started. Without this, it uses the one that is
               running, or asks.
  --profile    As fast as for users, to test and to measure. It has no hot reload.
  --release    The version for users.
  --wifi       Shows a code to scan with a phone in the same Wi-Fi. No cable is needed. Android
               can install the app from there, and an iPhone needs to have it already.
  --host       With --wifi, the address of this computer, if it is in more than one network.
  --port       For the web. The default is 8080.

everyrust build <web | ios | ipa | apk | appbundle> [--profile | --release | --debug]
  Builds the version for users, and says where it is.

  web          A folder for any web server.
  ipa          For the App Store and TestFlight. With --no-codesign, an archive without a
               signature.
  ios          An .app for a device. With --simulator, for a simulator.
  appbundle    For Google Play.
  apk          For Android, without a store. With --qr, a phone in the same Wi-Fi can scan a
               code to install it.

everyrust devices
  Shows where `everyrust run` can open the app.

everyrust emulators [--launch <name>]
  Shows the simulators and emulators, or starts one.

everyrust install [-d <device>] [--profile | --release]
  Builds the app and installs it, but doesn't open it.

everyrust logs [-d <device>]
  Shows what the app writes to its log.

everyrust screenshot [-d <device>] [-o <file>]
  Saves what a simulator, an emulator or an Android phone shows.

everyrust symbolize <file>
  Shows where the app crashed on Android. The file has the text from Logcat.

everyrust test [<options of cargo test>]
  Runs the tests of the app.

everyrust analyze
  Looks for mistakes in the code, with Clippy.

everyrust format [--check]
  Gives the code the usual form.

everyrust pub <get | add | remove | upgrade | outdated | deps>
  The packages of the app. Cargo does the work, so `cargo add` is the same.

everyrust clean
  Deletes what builds made.

everyrust doctor
  Says what is missing on this computer to build for each platform.

everyrust precache
  Downloads what Rust needs for each platform.

everyrust upgrade
everyrust downgrade <version>
  Installs the newest version of this command, or an older one.

everyrust completion <bash | zsh | fish>
  What your shell needs to complete commands with the Tab key.

everyrust dev, or everyrust attach
  Only the hot reload of `everyrust run`, for an app that you start from Xcode or
  Android Studio.

everyrust update
  Gives the app in this folder the version of Everyrust that this command has.

everyrust --version
";

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        [
            "new" | "create" | "run" | "build" | "install",
            "--help" | "-h",
        ] => print!("{HELP}"),
        ["new" | "create", ref rest @ ..] => return new(rest),
        ["add"] => {
            print!("Add one with `everyrust add <widget>`:\n\n{}", kit::list());
        }
        ["add", widget] if !widget.starts_with('-') => {
            let file = kit::add(widget, &here()?)?;
            println!("Created {}", file.display());
            println!("It is yours to change. The comment in it says how to use it.");
        }
        ["run", ref options @ ..] => return run::run(&here()?, &Run::read(options)?),
        ["build", ref options @ ..] => return build::build(&here()?, &Build::read(options)?),
        ["test", ref options @ ..] => return build::test(&here()?, options),
        ["clean"] => return build::clean(&here()?),
        ["analyze", ref options @ ..] => return setup::analyze(&here()?, options),
        ["format", ref options @ ..] => return setup::format(&here()?, options),
        ["pub", ref options @ ..] => return setup::packages(&here()?, options),
        ["install", ref options @ ..] => {
            return session::install(&here()?, &Run::read(options)?);
        }
        ["logs"] => return session::logs(&here()?, None),
        ["logs", "-d" | "--device", device] => return session::logs(&here()?, Some(device)),
        ["screenshot", ref options @ ..] => {
            let (device, file) = arguments::screenshot(options)?;
            return session::screenshot(device, file);
        }
        ["symbolize", file] if !file.starts_with('-') => {
            return session::symbolize(&here()?, file);
        }
        ["precache"] => return setup::precache(&here()?),
        ["upgrade"] => return setup::upgrade(None),
        ["downgrade", version] if !version.starts_with('-') => {
            return setup::upgrade(Some(version));
        }
        ["completion", shell] if !shell.starts_with('-') => return setup::completion(shell),
        ["devices" | "device"] => device::list(),
        ["emulators"] => device::list_emulators(),
        ["emulators", "--launch", name] => return device::launch(name),
        ["doctor"] => doctor::run(&here()?),
        ["dev" | "attach"] => return everyrust_dev::run(&here()?),
        [everyrust_dev::RUN_APP, library, port] => return everyrust_dev::run_app(library, port),
        ["update"] => {
            let old = framework::update(&here()?)?;
            println!("Everyrust was {old}, and is now {}.", framework::VERSION);
            println!(
                "What is different: https://github.com/everyrust/everyrust/blob/main/CHANGELOG.md"
            );
        }
        ["--version" | "-V"] => println!("everyrust {}", framework::VERSION),
        [] | ["help" | "--help" | "-h"] | [_, "--help" | "-h"] => {
            print!("{HELP}");
        }
        _ => return not_understood(),
    }
    Ok(())
}

fn here() -> Result<PathBuf> {
    Ok(std::env::current_dir()?)
}

fn not_understood() -> Result<()> {
    bail!("could not understand the command\n\n{HELP}")
}

fn new(arguments: &[&str]) -> Result<()> {
    let (mut folder, mut id, mut path) = (None, None, None);
    let mut arguments = arguments.iter().copied();
    while let Some(argument) = arguments.next() {
        let (place, value) = match argument {
            "--id" => (&mut id, arguments.next()),
            "--path" => (&mut path, arguments.next()),
            _ if argument.starts_with('-') => return not_understood(),
            _ => (&mut folder, Some(argument)),
        };
        if value.is_none() || place.is_some() {
            return not_understood();
        }
        *place = value;
    }
    let Some(folder) = folder else {
        return not_understood();
    };

    let folder = PathBuf::from(folder);
    let names = Names::new(&folder, id)?;
    project::create(&folder, &names, path.map(Path::new))?;

    println!("Created {} in {}", names.display, folder.display());
    println!();
    println!("Run it:");
    println!("  cd {:?}", folder.display().to_string());
    println!("  everyrust run");
    println!();
    println!("`everyrust doctor` says what is missing for iOS or Android.");
    Ok(())
}
