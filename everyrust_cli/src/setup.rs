//! Commands for this computer and for the code of the app: `precache`, `upgrade`, `downgrade`,
//! `completion`, `analyze`, `format` and `pub`.

use std::{env, path::Path, process::Command};

use anyhow::{Context, Result, bail, ensure};

use crate::{app::App, tools};

pub const TARGETS: [&str; 4] = [
    "wasm32-unknown-unknown",
    "aarch64-apple-ios",
    "aarch64-apple-ios-sim",
    "aarch64-linux-android",
];

/// The same script as for a new installation. It checks what it downloads.
const INSTALL: &str = include_str!("../../install.sh");

/// All commands, for the shells.
const COMMANDS: &str = "add analyze attach build clean completion create dev devices doctor \
    downgrade emulators format help install logs new precache pub run screenshot symbolize test \
    update upgrade";

/// Downloads what the first build needs, so that it can be made without a network.
pub fn precache(here: &Path) -> Result<()> {
    let ios = cfg!(target_os = "macos");
    let targets = TARGETS
        .iter()
        .filter(|target| ios || !target.contains("ios"));
    tools::show(
        Command::new("rustup")
            .args(["target", "add"])
            .args(targets)
            .current_dir(here),
    )?;
    if let Ok(app) = App::find(here) {
        tools::show(tools::cargo().arg("fetch").current_dir(app.folder))?;
    }
    println!("Everything for Rust is here.");
    Ok(())
}

/// Installs the newest version of this command, or `version`, in its place.
pub fn upgrade(version: Option<&str>) -> Result<()> {
    ensure!(
        cfg!(unix),
        "this works on macOS and Linux. Here, install it again with cargo"
    );
    let program = env::current_exe()?.canonicalize()?;
    let folder = program.parent().context("this command has no folder")?;
    ensure!(
        !folder.ancestors().any(|folder| folder.ends_with("target")),
        "this command was built from a clone of Everyrust. Use `git pull` there"
    );
    let mut command = Command::new("sh");
    command
        .args(["-c", INSTALL])
        .env("EVERYRUST_INSTALL_DIR", folder)
        // `EVERYRUST_URL` would win over the version.
        .env_remove("EVERYRUST_VERSION")
        .env_remove("EVERYRUST_URL");
    if let Some(version) = version {
        command.env("EVERYRUST_VERSION", tag(version)?);
    }
    tools::show(&mut command)?;
    println!("\n`everyrust update`, in the folder of an app, gives the app this version too.");
    Ok(())
}

/// The tag of a release: `v0.0.1`.
fn tag(version: &str) -> Result<String> {
    let number = version.strip_prefix('v').unwrap_or(version);
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = number.split('.').collect();
    ensure!(
        parts.len() == 3 && parts.into_iter().all(is_number),
        "{version:?} is not a version, such as 0.0.1"
    );
    Ok(format!("v{number}"))
}

/// Looks for mistakes without running the app.
pub fn analyze(here: &Path, arguments: &[&str]) -> Result<()> {
    let app = App::find(here)?;
    tools::show(
        tools::cargo()
            .args(["clippy", "--workspace", "--all-targets"])
            .args(arguments)
            .current_dir(app.folder),
    )
}

/// Gives the code the usual form. With `--check`, it only says if something is different.
pub fn format(here: &Path, arguments: &[&str]) -> Result<()> {
    let app = App::find(here)?;
    // Not `--all`, which would change the copy of Everyrust too.
    let web = app.web_package()?;
    let library = app.package()?;
    tools::show(
        tools::cargo()
            .args(["fmt", "--package", &library, "--package", &web])
            .args(arguments)
            .current_dir(app.folder),
    )
}

/// Packages, with the words of Flutter. Cargo does the work.
pub fn packages(here: &Path, arguments: &[&str]) -> Result<()> {
    let app = App::find(here)?;
    let Some((command, rest)) = arguments.split_first() else {
        bail!("use `everyrust pub` with get, add, remove, upgrade, outdated or deps");
    };
    let translated: &[&str] = match *command {
        "get" => &["fetch"],
        "add" => &["add"],
        "remove" => &["remove"],
        "upgrade" => &["update"],
        "outdated" => &["update", "--dry-run", "--verbose"],
        "deps" => &["tree"],
        other => bail!("there is no `everyrust pub {other}`. Use cargo for everything else"),
    };
    tools::show(
        tools::cargo()
            .args(translated)
            .args(rest)
            .current_dir(app.crate_folder()),
    )
}

/// What a shell needs to complete the commands with the Tab key.
pub fn completion(shell: &str) -> Result<()> {
    let products = "web ios ipa apk appbundle";
    match shell {
        "bash" => println!(
            "_everyrust() {{
    local words=\"\"
    case \"$COMP_CWORD:${{COMP_WORDS[1]}}\" in
        1:*) words=\"{COMMANDS}\" ;;
        2:build) words=\"{products}\" ;;
    esac
    COMPREPLY=($(compgen -W \"$words\" -- \"${{COMP_WORDS[COMP_CWORD]}}\"))
}}
complete -o default -F _everyrust everyrust"
        ),
        "zsh" => println!(
            "#compdef everyrust
_everyrust() {{
    if (( CURRENT == 2 )); then
        compadd {COMMANDS}
    elif (( CURRENT == 3 )) && [[ $words[2] == build ]]; then
        compadd {products}
    else
        _files
    fi
}}
compdef _everyrust everyrust"
        ),
        "fish" => println!(
            "complete -c everyrust -n __fish_use_subcommand -f -a \"{COMMANDS}\"
complete -c everyrust -n \"__fish_seen_subcommand_from build\" -f -a \"{products}\""
        ),
        _ => bail!("use bash, zsh or fish"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_versions_become_tags() {
        assert_eq!(tag("0.0.1").unwrap(), "v0.0.1");
        assert_eq!(tag("v1.2.30").unwrap(), "v1.2.30");
        for wrong in ["", "1.2", "1.2.x", "1..2", "../../1.2.3", "main"] {
            assert!(tag(wrong).is_err(), "{wrong}");
        }
    }
}
