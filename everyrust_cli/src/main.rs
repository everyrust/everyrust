//! The command `everyrust`.

mod framework;
mod kit;
mod name;
mod project;

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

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

everyrust dev
  Hot reload for iOS and Android. Start it in the folder of your app, and then run the
  app from Xcode or Android Studio. After you save a file, the open app has the new code.
  For the web, `cargo run -p <app>_web` does the same.

everyrust update
  Gives the app in this folder the version of Everyrust that this command has.

everyrust --version
";

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["new", "--help" | "-h"] => print!("{HELP}"),
        ["new", ref rest @ ..] => return new(rest),
        ["add"] => {
            print!("Add one with `everyrust add <widget>`:\n\n{}", kit::list());
        }
        ["add", widget] if !widget.starts_with('-') => {
            let file = kit::add(widget, &std::env::current_dir()?)?;
            println!("Created {}", file.display());
            println!("It is yours to change. The comment in it says how to use it.");
        }
        ["dev"] => return everyrust_dev::run(&std::env::current_dir()?),
        [everyrust_dev::RUN_APP, library, port] => return everyrust_dev::run_app(library, port),
        ["update"] => {
            let old = framework::update(&std::env::current_dir()?)?;
            println!("Everyrust was {old}, and is now {}.", framework::VERSION);
            println!(
                "What is different: https://github.com/everyrust/everyrust/blob/main/CHANGELOG.md"
            );
        }
        ["--version" | "-V"] => println!("everyrust {}", framework::VERSION),
        [] | ["help" | "--help" | "-h"] | ["add" | "dev" | "update", "--help" | "-h"] => {
            print!("{HELP}");
        }
        _ => return not_understood(),
    }
    Ok(())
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
    println!("Run it in the browser:");
    println!("  cd {:?}", folder.display().to_string());
    println!("  cargo run -p {}_web", names.library);
    println!();
    println!("README.md in the folder says how to run it on iOS and Android.");
    Ok(())
}
