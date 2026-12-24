//! The command `everyrust`.

mod kit;
mod name;
mod project;

use std::path::PathBuf;

use anyhow::{Result, bail};

use name::Names;

const HELP: &str = "\
Makes apps for iOS, Android and the web.

everyrust new <folder> [--id <id>]
  Creates an app.

  <folder>   A new folder. Its name is the name of the app, such as my-app.
  --id <id>  The app's id in the app stores, such as bt.example.myapp.
             The default is com.example and the name.

everyrust add [<widget>]
  Copies a widget into the ui folder of your app. The code is yours to change.
  Without a name, it says which widgets there are.

everyrust dev
  Hot reload for iOS and Android. Start it in the folder of your app, and then run the
  app from Xcode or Android Studio. After you save a file, the open app has the new code.
  For the web, `cargo run -p <app>_web` does the same.
";

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (folder, id) = match arguments[..] {
        ["new", folder] if !folder.starts_with('-') => (folder, None),
        ["new", folder, "--id", id] | ["new", "--id", id, folder] => (folder, Some(id)),
        ["add"] => {
            print!("Add one with `everyrust add <widget>`:\n\n{}", kit::list());
            return Ok(());
        }
        ["add", widget] if !widget.starts_with('-') => {
            let file = kit::add(widget, &std::env::current_dir()?)?;
            println!("Created {}", file.display());
            println!("It is yours to change. The comment in it says how to use it.");
            return Ok(());
        }
        ["dev"] => return everyrust_dev::run(&std::env::current_dir()?),
        [everyrust_dev::RUN_APP, library, port] => return everyrust_dev::run_app(library, port),
        [] | ["help" | "--help" | "-h"] | ["new" | "add" | "dev", "--help" | "-h"] => {
            print!("{HELP}");
            return Ok(());
        }
        _ => bail!("could not understand the command\n\n{HELP}"),
    };

    let folder = PathBuf::from(folder);
    let names = Names::new(&folder, id)?;
    project::create(&folder, &names)?;

    println!("Created {} in {}", names.display, folder.display());
    println!();
    println!("Run it in the browser:");
    println!("  cd {:?}", folder.display().to_string());
    println!("  cargo run -p {}_web", names.library);
    println!();
    println!("README.md in the folder says how to run it on iOS and Android.");
    Ok(())
}
