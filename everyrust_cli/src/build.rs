//! `everyrust build`, `everyrust test` and `everyrust clean`

use std::{fs, path::Path, thread};

use anyhow::{Context, Result};

use crate::{
    app::{App, Ios},
    arguments::{Build, Mode, Product},
    device::is_own_folder,
    network::{self, Network, Offer},
    run::SIGNING,
    tools,
};

pub fn build(here: &Path, options: &Build) -> Result<()> {
    let app = App::find(here)?;
    let mode = options.mode;
    let file = match options.product {
        Product::Web => {
            println!("Building for the web ({})", mode.gradle());
            let package = app.web_package()?;
            tools::show(
                tools::cargo()
                    .args(["run", "--quiet", "--package", &package, "--", "build"])
                    .current_dir(&app.folder)
                    .env("APP_ENV", mode.app_env()),
            )?;
            app.folder.join("target/web/site")
        }
        Product::Ios => {
            let target = match (options.simulator, options.sign) {
                (true, _) => Ios::Simulator(None),
                (false, true) => Ios::Device(None),
                (false, false) => Ios::Unsigned,
            };
            app.build_ios(mode, target)?
        }
        Product::Ipa => app.build_ipa(mode, options.sign)?,
        Product::Apk => app.build_apk(mode)?.file,
        Product::AppBundle => app.build_app_bundle(mode)?,
    };
    if options.product == Product::Web {
        // It has said where it is.
        println!("Put this folder on any web server.");
        return Ok(());
    }
    println!("\nBuilt {}{}", file.display(), size(&file));
    match options.product {
        Product::Ipa if options.sign => {
            println!("Send it to App Store Connect with the app Transporter.");
        }
        Product::Apk if file.to_string_lossy().ends_with("-unsigned.apk") => not_signed(),
        Product::AppBundle if !is_signed(&fs::read(&file)?) => not_signed(),
        Product::Apk if options.qr => {
            network::share(
                app.package()?,
                &Network::new(options.host)?,
                Offer::Apk(file),
            )?;
            println!("Ctrl+C stops this.");
            loop {
                thread::park();
            }
        }
        // Gradle signs the other builds with the debug key, so they can be installed.
        Product::AppBundle if mode != Mode::Release => println!(
            "It is signed with the debug key, so Google Play doesn't take it. For the store, use \
             --release with your key: {SIGNING}"
        ),
        _ => {}
    }
    Ok(())
}

fn not_signed() {
    println!("It is not signed, so no phone and no store takes it. Add your key: {SIGNING}");
}

fn size(file: &Path) -> String {
    match fs::metadata(file) {
        #[allow(clippy::cast_precision_loss)] // One digit is shown.
        Ok(data) if data.is_file() => format!(" ({:.1} MB)", data.len() as f64 / 1e6),
        _ => String::new(),
    }
}

/// A signed bundle has the signature as a file such as `META-INF/KEY.RSA`. Names of files are
/// not compressed.
fn is_signed(bundle: &[u8]) -> bool {
    const FOLDER: &[u8] = b"META-INF/";
    bundle
        .windows(FOLDER.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == FOLDER)
        .any(|(index, _)| {
            let name = &bundle[index + FOLDER.len()..];
            let name = &name[..name.len().min(64)];
            let end = name.iter().position(|byte| {
                !byte.is_ascii_alphanumeric() && !matches!(byte, b'.' | b'_' | b'-')
            });
            let name = &name[..end.unwrap_or(name.len())];
            [&b".RSA"[..], b".EC", b".DSA"]
                .iter()
                .any(|kind| name.windows(kind.len()).any(|part| part == *kind))
        })
}

/// Runs the tests of the app. `arguments` are for `cargo test`.
pub fn test(here: &Path, arguments: &[&str]) -> Result<()> {
    let app = App::find(here)?;
    let mut command = tools::cargo();
    tools::show(command.arg("test").args(arguments).current_dir(app.folder))
}

/// Deletes what builds made. All of it is made again by the next build.
pub fn clean(here: &Path) -> Result<()> {
    let app = App::find(here)?;
    let made = [
        "target",
        "android/build",
        "android/app/build",
        "android/.gradle",
        "android/.kotlin",
        ".everyrust/target",
        ".everyrust/android/everyrust-ui/build",
        ".everyrust/swift/EveryrustUI/.build",
    ];
    for folder in made {
        let path = app.folder.join(folder);
        if is_own_folder(&path) {
            fs::remove_dir_all(&path).with_context(|| format!("could not delete {folder}"))?;
            println!("Deleted {folder}");
        }
    }
    println!("The next build makes everything again.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_a_signature() {
        assert!(is_signed(b"PK..META-INF/UPLOAD.RSAPK.."));
        assert!(is_signed(b"META-INF/x.version PK META-INF/KEY0.EC\0"));
        assert!(!is_signed(b"META-INF/MANIFEST.MF\0 other.RSA"));
        assert!(!is_signed(b""));
    }
}
