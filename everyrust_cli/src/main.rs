//! The command `everyrust`.

mod name;
mod project;

use std::path::PathBuf;

use anyhow::{Result, bail};

use name::Names;

const HELP: &str = "\
Creates an app for iOS, Android and the web.

Usage: everyrust new <folder> [--id <id>]

  <folder>   A new folder. Its name is the name of the app, such as my-app.
  --id <id>  The app's id in the app stores, such as bt.example.myapp.
             The default is com.example and the name.
";

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (folder, id) = match arguments[..] {
        ["new", folder] if !folder.starts_with('-') => (folder, None),
        ["new", folder, "--id", id] | ["new", "--id", id, folder] => (folder, Some(id)),
        [] | ["help" | "--help" | "-h"] | ["new", "--help" | "-h"] => {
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
