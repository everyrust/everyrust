//! Puts the parts of Everyrust that an app needs into the command, so that a new app has them
//! without a download.

use std::{
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

const CRATES: [&str; 12] = [
    "everyrust_core",
    "everyrust_db",
    "everyrust_dev",
    "everyrust_http",
    "everyrust_kv",
    "everyrust_macros",
    "everyrust_photos",
    "everyrust_share",
    "everyrust_sync",
    "everyrust_time",
    "everyrust_ui",
    "everyrust_web",
];

/// Results of builds, and what belongs to one computer.
const SKIPPED: [&str; 4] = ["target", "build", "local.properties", "xcuserdata"];

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let everyrust = here.parent().unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    let mut files = Vec::new();
    for name in CRATES.iter().chain(&["android", "swift"]) {
        collect(&everyrust.join(name), &mut files);
    }
    for name in ["LICENSE", "NOTICE"] {
        files.push(everyrust.join(name));
    }
    files.sort();

    let mut code = String::from("&[\n");
    for file in &files {
        let name = file.strip_prefix(everyrust).unwrap();
        let name = name.to_str().unwrap().replace('\\', "/");
        let file = file.to_str().unwrap();
        writeln!(code, "({name:?}, include_bytes!({file:?})),").unwrap();
    }
    let workspace = out.join("Cargo.toml");
    fs::write(&workspace, only_these_crates(&everyrust.join("Cargo.toml"))).unwrap();
    let workspace = workspace.to_str().unwrap();
    writeln!(code, "(\"Cargo.toml\", include_bytes!({workspace:?})),\n]").unwrap();
    fs::write(out.join("framework.rs"), code).unwrap();
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    println!("cargo::rerun-if-changed={}", folder.display());
    let is_crate = folder.join("Cargo.toml").exists();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        // An app doesn't run the tests of the crates.
        let is_test = is_crate && matches!(name, "tests" | "benches");
        if name.starts_with('.') || SKIPPED.contains(&name) || is_test {
            continue;
        }
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// The settings that the crates share, without the crates that are not there.
fn only_these_crates(manifest: &Path) -> String {
    println!("cargo::rerun-if-changed={}", manifest.display());
    let text = fs::read_to_string(manifest).unwrap();
    let (before, rest) = text.split_once("members = [").unwrap();
    let (_, after) = rest.split_once(']').unwrap();
    format!("{before}members = {CRATES:?}{after}")
}
