//! Builds an Everyrust app for browsers, and serves it on this computer.
//!
//! An app has a small program that calls [`run`]. It has to be in the same workspace as
//! the app: `wasm-bindgen` needs the same version in both, and one `Cargo.lock` makes
//! sure of that.

use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use wasm_bindgen_cli_support::Bindgen;

const ADDRESS: &str = "127.0.0.1:8080";
const TARGET: &str = "wasm32-unknown-unknown";

/// Build the app, and then serve it unless the program's first argument is `build`.
///
/// The app can read the variable `APP_ENV` with `option_env!`. If it is not set, it is
/// `production` with the argument `build`, and otherwise `debug`.
///
/// `here` is the folder of the program, `env!("CARGO_MANIFEST_DIR")`. Its folder `page`
/// has the files to add to the site. The app is in `shared` next to it, or in the folder
/// around it. `library` is the name of the app's library.
///
/// # Errors
///
/// Fails if the app doesn't compile, or if the server can't start.
pub fn run(here: &str, library: &str) -> Result<()> {
    let only_build = env::args().nth(1).as_deref() == Some("build");
    let site = build(Path::new(here), library, only_build)?;
    println!("Built {}", site.display());
    if !only_build {
        serve(&site)?;
    }
    Ok(())
}

/// The file is downloaded, so its size matters more than for other platforms.
const PROFILE: [&str; 6] = [
    r#"profile.web.inherits="release""#,
    r#"profile.web.opt-level="s""#,
    r#"profile.web.strip="debuginfo""#,
    r#"profile.web.panic="abort""#,
    "profile.web.lto=true",
    "profile.web.codegen-units=1",
];

fn build(here: &Path, library: &str, for_users: bool) -> Result<PathBuf> {
    let target = here.with_file_name("target").join("web");
    let site = target.join("site");

    let shared = here.with_file_name("shared").join("Cargo.toml");
    let manifest = if shared.is_file() {
        shared
    } else {
        here.with_file_name("Cargo.toml")
    };
    let default = if for_users { "production" } else { "debug" };
    let app_env = env::var_os("APP_ENV").unwrap_or_else(|| default.into());
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["rustc", "--lib", "--crate-type", "cdylib"])
        .args(["--profile", "web", "--target", TARGET])
        .args(PROFILE.iter().flat_map(|option| ["--config", option]))
        .arg("--manifest-path")
        .arg(manifest)
        .arg("--target-dir")
        .arg(&target)
        .env("APP_ENV", app_env)
        .status()
        .context("could not start cargo")?;
    ensure!(status.success(), "the app did not compile");

    Bindgen::new()
        .input_path(target.join(TARGET).join(format!("web/{library}.wasm")))
        .web(true)?
        .typescript(false)
        .omit_default_module_path(false)
        .remove_name_section(true)
        .remove_producers_section(true)
        .generate(&site)?;
    for page in fs::read_dir(here.join("page"))? {
        let page = page?;
        fs::copy(page.path(), site.join(page.file_name()))?;
    }
    Ok(site)
}

fn serve(site: &Path) -> Result<()> {
    let listener =
        TcpListener::bind(ADDRESS).with_context(|| format!("could not listen on {ADDRESS}"))?;
    println!("Open http://localhost:8080 (Ctrl+C stops the server)");
    for stream in listener.incoming() {
        let site = site.to_owned();
        thread::spawn(move || {
            if let Err(error) = stream.map_err(Into::into).and_then(|s| answer(s, &site)) {
                eprintln!("{error:#}");
            }
        });
    }
    Ok(())
}

fn answer(mut stream: TcpStream, site: &Path) -> Result<()> {
    // Browsers also open connections that they don't use.
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut lines = BufReader::new(&stream).lines();
    let Some(Ok(request)) = lines.next() else {
        return Ok(());
    };
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let path = request.split(' ').nth(1).unwrap_or_default();
    let name = match path.split('?').next().unwrap_or_default() {
        "/" => "index.html",
        path => path.trim_start_matches('/'),
    };
    // Only files that are directly in the folder, so a path can't lead out of it.
    let file = fs::read_dir(site)?
        .filter_map(Result::ok)
        .find(|file| file.file_name() == name);

    let (status, body) = match file {
        Some(file) => ("200 OK", fs::read(file.path())?),
        None => ("404 Not Found", b"Not found".to_vec()),
    };
    let kind = match Path::new(name).extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "text/plain",
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    Ok(())
}
