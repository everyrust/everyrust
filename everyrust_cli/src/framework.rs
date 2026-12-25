//! The copy of Everyrust in each app.

use std::{fs, io, path::Path};

use anyhow::{Context, Result, bail, ensure};

use crate::project::write;

/// The folder in the app.
pub const FOLDER: &str = ".everyrust";

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Says that this command made the folder, and from which version.
const MARKER: &str = "VERSION";

const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/framework.rs"));

/// Writes Everyrust into the folder of an app.
pub fn install(app: &Path) -> Result<()> {
    write_to(&app.join(FOLDER))
}

fn write_to(folder: &Path) -> Result<()> {
    for (path, content) in FILES {
        write(&folder.join(path), content)?;
    }
    write(&folder.join(MARKER), format!("{VERSION}\n").as_bytes())
}

/// Replaces the Everyrust of the app in `app` with the one in this command. Gives the version
/// that was there.
pub fn update(app: &Path) -> Result<String> {
    let folder = app.join(FOLDER);
    let old = match fs::read_to_string(folder.join(MARKER)) {
        Ok(old) => old.trim().to_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => bail!(
            "there is no {FOLDER} here. Start this in the folder of an app that `everyrust new` made"
        ),
        Err(error) => bail!("could not read {}: {error}", folder.display()),
    };
    // The old one stays until the new one is complete.
    let new = app.join(".everyrust-new");
    let before = app.join(".everyrust-old");
    for left_over in [&new, &before] {
        ensure!(
            !left_over.exists(),
            "{} is left from an update that did not finish. Look at it, and then delete it",
            left_over.display()
        );
    }
    write_to(&new)?;
    fs::rename(&folder, &before)
        .and_then(|()| fs::rename(&new, &folder))
        .context("could not replace the old version")?;
    fs::remove_dir_all(&before)
        .with_context(|| format!("could not delete {}", before.display()))?;
    Ok(old)
}
