//! Builds an Everyrust app for browsers, and serves it on this computer. After a change, it
//! builds the app again, and the open page shows it.
//!
//! An app has a small program that calls [`run`]. It has to be in the same workspace as
//! the app: `wasm-bindgen` needs the same version in both, and one `Cargo.lock` makes
//! sure of that.

use std::{
    env, fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use everyrust_dev::Watcher;
use wasm_bindgen_cli_support::Bindgen;

/// The port of the server, unless the program has the argument `--port`.
const DEFAULT_PORT: u16 = 8080;
const TARGET: &str = "wasm32-unknown-unknown";

/// Build the app, and then serve it unless the program has the argument `build`. With `serve`,
/// it serves what users get.
///
/// While it serves the app, it builds it again after each change. The page then loads the new
/// code, and the app is where it was.
///
/// The server is at `http://localhost:8080`. With the argument `--port`, such as
/// `cargo run -p my_app_web -- --port 8081`, it uses another port, so that two apps can run
/// at the same time. `--port` can't go with `build`, which serves nothing.
///
/// The app can read the variable `APP_ENV` with `option_env!`. If it is not set, it is
/// `production` with `build` or `serve`, and otherwise `debug`.
///
/// `here` is the folder of the program, `env!("CARGO_MANIFEST_DIR")`. Its folder `page`
/// has the files to add to the site. The app is in `shared` next to it, or in the folder
/// around it. `library` is the name of the app's library.
///
/// # Errors
///
/// Fails if an argument is wrong, if the port is taken, if the app doesn't compile, or if the
/// server can't start.
pub fn run(here: &str, library: &str) -> Result<()> {
    let Options {
        only_build,
        for_users,
        port,
    } = Options::parse(env::args().skip(1))?;
    // Before the build, which can take a while, so that a taken port is found at once. It only
    // listens after the build, so a browser doesn't wait for a page that isn't there yet.
    if !only_build {
        drop(listen(port)?);
    }
    let here = Path::new(here);
    let mut watcher = Watcher::new(here.parent().unwrap_or(here));
    let site = build(here, library, for_users)?;
    println!("Built {}", site.display());
    if only_build {
        return Ok(());
    }
    let version = Version::default();
    serve(listen(port)?, site, (!for_users).then(|| version.clone()))?;
    if for_users {
        loop {
            thread::park();
        }
    }
    loop {
        watcher.wait();
        let start = Instant::now();
        match build(here, library, false) {
            Ok(_) => {
                println!("Built in {:.1} s", start.elapsed().as_secs_f32());
                version.increase();
            }
            // Cargo has said what is wrong. The page goes on with the old code.
            Err(error) => println!("{error:#}. Waiting for a change"),
        }
    }
}

/// What the program's arguments ask for.
#[derive(Debug, PartialEq, Eq)]
struct Options {
    only_build: bool,
    /// What users get, without hot reload. Also with `build`.
    for_users: bool,
    port: u16,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut options = Self {
            only_build: false,
            for_users: false,
            port: DEFAULT_PORT,
        };
        let mut has_port = false;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let port = match arg.as_str() {
                "build" => {
                    options.only_build = true;
                    options.for_users = true;
                    continue;
                }
                "serve" => {
                    options.for_users = true;
                    continue;
                }
                "--port" => args
                    .next()
                    .context("`--port` needs a number after it, such as `--port 8081`")?,
                _ => match arg.strip_prefix("--port=") {
                    Some(port) => port.to_owned(),
                    None => {
                        bail!("`{arg}` is not an argument. Use `build`, `serve` or `--port 8081`")
                    }
                },
            };
            has_port = true;
            options.port = match port.parse() {
                Ok(port) if port != 0 => port,
                _ => bail!(
                    "`{port}` is not a port. Choose a number from 1 to 65535, such as `--port 8081`"
                ),
            };
        }
        ensure!(
            !(options.only_build && has_port),
            "`build` only builds the app, so it doesn't need `--port`"
        );
        Ok(options)
    }
}

/// Listens on this computer only. If the port is taken, the error says how to choose another.
fn listen(port: u16) -> Result<TcpListener> {
    let taken = || {
        let other = free_port_after(port);
        // Cargo says which package it runs.
        let command = env::var("CARGO_PKG_NAME").map_or_else(
            |_| format!("the argument `--port {other}`"),
            |package| format!("`cargo run -p {package} -- --port {other}`"),
        );
        anyhow!(
            "port {port} is taken, perhaps by another app that runs. Stop that app, or choose \
             another port with {command}"
        )
    };
    if answers(port) {
        return Err(taken());
    }
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        if error.kind() == ErrorKind::AddrInUse {
            taken()
        } else {
            anyhow!(error).context(format!("could not listen on port {port}"))
        }
    })
}

/// Whether another program answers at `localhost:port`. On macOS and Linux, the server can
/// listen on a port that a program already uses for all addresses or for IPv6, and the
/// browser would then find that program.
fn answers(port: u16) -> bool {
    [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()]
        .into_iter()
        .any(|ip| {
            let address = SocketAddr::new(ip, port);
            TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok()
        })
}

/// The first port after `port` that is free now, or 8081 if none of the next ones is.
fn free_port_after(port: u16) -> u16 {
    (port.saturating_add(1)..=port.saturating_add(100))
        .filter(|&other| other != port)
        .find(|&other| !answers(other) && TcpListener::bind((Ipv4Addr::LOCALHOST, other)).is_ok())
        .unwrap_or(DEFAULT_PORT + 1)
}

/// How often the app was built again.
#[derive(Clone, Default)]
struct Version(Arc<(Mutex<u64>, Condvar)>);

impl Version {
    fn increase(&self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.0.1.notify_all();
    }

    /// Waits some seconds for a version that is not `known`.
    fn after(&self, known: Option<u64>) -> u64 {
        let is_known = |version: &mut u64| Some(*version) == known;
        let (version, changed) = &*self.0;
        let version = version.lock().unwrap_or_else(PoisonError::into_inner);
        *changed
            .wait_timeout_while(version, Duration::from_secs(20), is_known)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

/// Added to the page while it is served from here. The app keeps what happened when it gets the
/// event, and uses it after the page has loaded.
const RELOAD: &str = r#"<script type="module">
let known = "";
for (;;) {
  try {
    const answer = await fetch("/everyrust-version?" + known);
    const version = await answer.text();
    if (known !== "" && version !== known) {
      window.dispatchEvent(new Event("everyrust-reload"));
      location.reload();
      break;
    }
    known = version;
  } catch {
    // The server was stopped. It can come back.
    await new Promise((done) => setTimeout(done, 1000));
  }
}
</script>
"#;

/// During development, the time until a change is on the page matters most. What the app uses
/// is built only once.
const DEV_PROFILE: [&str; 5] = [
    r#"profile.web-dev.inherits="dev""#,
    "profile.web-dev.opt-level=1",
    r#"profile.web-dev.package."*".opt-level=2"#,
    "profile.web-dev.debug=false",
    r#"profile.web-dev.panic="abort""#,
];

/// Users download the file, so its size matters more than for other platforms.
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
    let (profile, options): (_, &[_]) = if for_users {
        ("web", &PROFILE)
    } else {
        ("web-dev", &DEV_PROFILE)
    };
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["rustc", "--lib", "--crate-type", "cdylib"])
        .args(["--quiet", "--profile", profile, "--target", TARGET])
        .args(options.iter().flat_map(|option| ["--config", option]))
        .arg("--manifest-path")
        .arg(manifest)
        .arg("--target-dir")
        .arg(&target)
        .env("APP_ENV", app_env)
        .status()
        .context("could not start cargo")?;
    ensure!(status.success(), "the app did not compile");

    Bindgen::new()
        .input_path(
            target
                .join(TARGET)
                .join(format!("{profile}/{library}.wasm")),
        )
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

/// With `version`, the page loads again after a change.
fn serve(listener: TcpListener, site: PathBuf, version: Option<Version>) -> Result<()> {
    let port = listener.local_addr()?.port();
    println!("Open http://localhost:{port} (Ctrl+C stops the server)");
    if version.is_some() {
        println!("Change the code and save, and the open page shows it");
    }
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (site, version) = (site.clone(), version.clone());
            thread::spawn(move || {
                let stream = stream.map_err(Into::into);
                if let Err(error) = stream.and_then(|s| answer(s, &site, version.as_ref())) {
                    eprintln!("{error:#}");
                }
            });
        }
    });
    Ok(())
}

fn answer(mut stream: TcpStream, site: &Path, version: Option<&Version>) -> Result<()> {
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
    if let (Some(version), Some(known)) = (version, path.strip_prefix("/everyrust-version?")) {
        let version = version.after(known.parse().ok()).to_string();
        // An error only says that the page was closed.
        let _ = respond(&mut stream, "200 OK", "text/plain", version.as_bytes());
        return Ok(());
    }
    let name = match path.split('?').next().unwrap_or_default() {
        "/" => "index.html",
        // A link to a screen of the app. The app reads the address.
        path if !path.contains('.') => "index.html",
        path => path.trim_start_matches('/'),
    };
    // Only files that are directly in the folder, so a path can't lead out of it.
    let file = fs::read_dir(site)?
        .filter_map(Result::ok)
        .find(|file| file.file_name() == name);

    let (status, mut body) = match file {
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
    if name == "index.html" && version.is_some() {
        body.extend_from_slice(RELOAD.as_bytes());
    }
    respond(&mut stream, status, kind, &body)
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options> {
        Options::parse(args.iter().map(ToString::to_string))
    }

    #[test]
    fn port_8080_without_arguments() {
        let options = parse(&[]).unwrap();
        assert_eq!(
            options,
            Options {
                only_build: false,
                for_users: false,
                port: 8080
            }
        );
    }

    #[test]
    fn port_from_argument() {
        assert_eq!(parse(&["--port", "8081"]).unwrap().port, 8081);
        assert_eq!(parse(&["--port=3000"]).unwrap().port, 3000);
    }

    #[test]
    fn build_and_serve_are_for_users() {
        let build = parse(&["build"]).unwrap();
        assert!(build.only_build && build.for_users);
        let serve = parse(&["serve", "--port", "9000"]).unwrap();
        assert!(!serve.only_build && serve.for_users);
        assert_eq!(serve.port, 9000);
    }

    #[test]
    fn build_without_port() {
        for args in [&["build", "--port", "9000"][..], &["--port=8080", "build"]] {
            let error = parse(args).unwrap_err().to_string();
            assert!(error.contains("doesn't need `--port`"), "{args:?}: {error}");
        }
    }

    #[test]
    fn wrong_ports_say_what_to_use() {
        for args in [
            &["--port"][..],
            &["--port", "abc"],
            &["--port", "0"],
            &["--port=70000"],
        ] {
            let error = parse(args).unwrap_err().to_string();
            assert!(error.contains("--port 8081"), "{args:?}: {error}");
        }
    }

    #[test]
    fn unknown_argument_is_an_error() {
        let error = parse(&["--prot", "8081"]).unwrap_err().to_string();
        assert!(error.contains("`--prot`"), "{error}");
    }

    #[test]
    fn listens_on_a_free_port() {
        // The system chooses a free port for 0.
        let listener = listen(0).unwrap();
        assert_ne!(listener.local_addr().unwrap().port(), 0);
    }

    #[test]
    fn taken_port_says_how_to_choose_another() {
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        let error = listen(port).unwrap_err().to_string();
        assert!(error.contains(&format!("port {port} is taken")), "{error}");
        let other = free_port_after(port);
        assert_ne!(other, port);
        assert!(error.contains(&format!("--port {other}")), "{error}");
    }

    #[test]
    fn port_taken_for_ipv6_is_taken() {
        // Without IPv6 on this computer, there is nothing to test.
        let Ok(taken) = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)) else {
            return;
        };
        let port = taken.local_addr().unwrap().port();
        let error = listen(port).unwrap_err().to_string();
        assert!(error.contains(&format!("port {port} is taken")), "{error}");
    }

    #[test]
    fn suggested_port_is_free() {
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = first.local_addr().unwrap().port();
        let other = free_port_after(port);
        assert!(other != port && !answers(other), "{other}");
    }
}
