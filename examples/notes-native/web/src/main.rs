//! Builds the notes app for browsers, and serves it on this computer.
//!
//! `cargo run -p notes_web` builds and serves, and `cargo run -p notes_web -- build`
//! only builds.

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

fn main() -> Result<()> {
    let site = build()?;
    println!("Built {}", site.display());
    if env::args().nth(1).as_deref() != Some("build") {
        serve(&site)?;
    }
    Ok(())
}

fn build() -> Result<PathBuf> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = here.with_file_name("target").join("web");
    let site = target.join("site");

    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["rustc", "--lib", "--crate-type", "cdylib"])
        .args(["--profile", "web", "--target", TARGET])
        .arg("--manifest-path")
        .arg(here.with_file_name("shared").join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .status()
        .context("could not start cargo")?;
    ensure!(status.success(), "the app did not compile");

    Bindgen::new()
        .input_path(target.join(TARGET).join("web/notes_native.wasm"))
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
