//! `everyrust run`

use std::{
    io::{self, IsTerminal},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream},
    path::Path,
    process::Command,
    thread,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::json;

use crate::{
    app::{App, Ios},
    arguments::{Mode, Run},
    device::{self, Device, Kind, adb},
    network::{self, Network, Offer},
    session,
    tools::{self, xcrun},
};

/// The one of `everyrust_web`.
const WEB_PORT: u16 = 8080;

pub fn run(here: &Path, options: &Run) -> Result<()> {
    let app = App::find(here)?;
    if options.wifi {
        return wifi(app, options);
    }
    // A port is only for the web, so it chooses the browser, and nothing starts before.
    let wanted = match (options.device.as_deref(), options.port) {
        (None, Some(_)) => Some("web"),
        (wanted, _) => wanted,
    };
    if options.port.is_some() {
        ensure!(device::is_web(wanted), "--port is only for the web");
    }
    let device = device::choose(wanted)?;
    println!("Running on {}, the {}", device.name, device.kind.label());
    if device.kind == Kind::Web {
        ensure!(
            options.hot_reload || options.mode != Mode::Debug,
            "on the web, a debug build always has hot reload. Without it, use --profile"
        );
        return web(&app, options);
    }
    if options.hot_reload {
        // An iPhone can't reach this computer through its cable, but through the network.
        let network = if device.kind == Kind::Iphone {
            println!("The iPhone connects through the Wi-Fi, so it has to be in the same one");
            Some(Network::new(options.host)?)
        } else {
            None
        };
        let folder = app.folder.clone();
        let mode = options.mode;
        let key = network.as_ref().map(|network| network.key.clone());
        return everyrust_dev::run_with(&folder, key.as_deref(), move || {
            let opened = install(&app, &device, mode)
                .and_then(|installed| installed.open(&device, network.as_ref()));
            if let Err(error) = opened {
                eprintln!("Error: {error:#}");
                std::process::exit(1);
            }
            println!("\nThe app is open. Change the code and save, and it has the new code.");
            println!("r and Enter starts the app again, s takes a screenshot, and q stops this.\n");
            keys(&app, &device, network.as_ref());
        });
    }
    install(&app, &device, options.mode)?.open_with_log(&app, &device)
}

/// What the user can write while the app is open.
fn keys(app: &App, device: &Device, network: Option<&Network>) {
    let open = || {
        let id = if device.kind.is_android() {
            app.android_id()?
        } else {
            app.ios_id()?
        };
        Installed { id }.open(device, network)
    };
    for line in io::stdin().lines().map_while(Result::ok) {
        let result = match line.trim() {
            "r" | "R" => open(),
            "s" => session::screenshot(Some(&device.id), None),
            "q" => std::process::exit(0),
            _ => Ok(()),
        };
        if let Err(error) = result {
            println!("{error:#}");
        }
    }
}

/// An app on a device.
pub struct Installed {
    /// The bundle id, or the application id.
    pub id: String,
}

pub fn install(app: &App, device: &Device, mode: Mode) -> Result<Installed> {
    let id = &*device.id;
    if device.kind.is_android() {
        let apk = app.build_apk(mode)?;
        let file = apk.file.to_string_lossy();
        ensure!(
            !file.ends_with("-unsigned.apk"),
            "a release needs your signing key before it can be installed. To try the app as users \
             get it, use --profile. This is how to add a key: {SIGNING}"
        );
        let installed = tools::text(adb(id)?.args(["install", "-r", &file]));
        installed.map_err(|error| {
            if format!("{error:#}").contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
                return anyhow::anyhow!(
                    "the app is on the device already, from another computer or with another key. \
                     Remove it there first. This deletes its data"
                );
            }
            error
        })?;
        return Ok(Installed { id: apk.id });
    }

    let (target, mut tool) = if device.kind == Kind::Simulator {
        (Ios::Simulator(Some(id)), xcrun(["simctl", "install", id]))
    } else {
        let tool = ["devicectl", "device", "install", "app", "--device", id];
        (Ios::Device(Some(id)), xcrun(tool))
    };
    let bundle = app.build_ios(mode, target)?;
    tools::text(tool.arg(&bundle)).map_err(|error| {
        if format!("{error:#}")
            .to_lowercase()
            .contains("developer mode")
        {
            return anyhow::anyhow!(
                "{error:#}\n\nTurn on Developer Mode on the iPhone, in Settings, Privacy & \
                 Security. It starts again, and then asks once more"
            );
        }
        error
    })?;
    let bundle_id = tools::text(
        Command::new("plutil")
            .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
            .arg(bundle.join("Info.plist")),
    )?;
    Ok(Installed {
        id: bundle_id.trim().into(),
    })
}

const NOT_OPENED: &str = "could not open the app. Is the phone unlocked? The first time, trust the \
    developer on it, in Settings, General, VPN & Device Management";

/// How to sign an app for Android.
pub const SIGNING: &str = "https://developer.android.com/studio/publish/app-signing";

/// Whether the app gets its code from this computer while it runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reload {
    Yes,
    No,
}

impl Installed {
    /// Opens it from the start, and returns.
    /// An iPhone connects to `network`.
    fn open(&self, device: &Device, network: Option<&Network>) -> Result<()> {
        match device.kind {
            Kind::Simulator => {
                device::show_simulator(&device.id);
                let launch = ["simctl", "launch", "--terminate-running-process"];
                tools::text(xcrun(launch).args([&device.id, &self.id]))?;
            }
            Kind::Emulator | Kind::AndroidPhone => self.open_android(&device.id, Reload::Yes)?,
            Kind::Iphone => {
                let launch = ["devicectl", "device", "process", "launch"];
                let mut launch = xcrun(launch);
                launch.args(["--terminate-existing", "--device", &device.id]);
                if let Some(network) = network {
                    let variables = json!({ "EVERYRUST_DEV": network.variable() });
                    launch.args(["--environment-variables", &variables.to_string()]);
                }
                tools::text(launch.arg(&self.id)).context(NOT_OPENED)?;
            }
            Kind::Web => bail!("{} can't be used here", device.name),
        }
        Ok(())
    }

    fn open_android(&self, device: &str, reload: Reload) -> Result<()> {
        if reload == Reload::Yes {
            // The app connects when it starts, so this has to be there before.
            everyrust_dev::connect(device)?;
        }
        let shell = |arguments: &[&str]| tools::text(adb(device)?.arg("shell").args(arguments));
        shell(&["am", "force-stop", &self.id])?;
        let activity = shell(&["cmd", "package", "resolve-activity", "--brief", &self.id])?;
        let activity = activity
            .lines()
            .map(str::trim)
            .rfind(|line| line.contains('/'));
        let activity = activity.context("the app has nothing to open")?;
        let started = shell(&["am", "start", "-W", "-n", activity])?;
        ensure!(!started.contains("Error"), "{}", started.trim());
        Ok(())
    }

    /// Opens it, and shows what it writes to its log until the user stops this.
    pub fn open_with_log(&self, app: &App, device: &Device) -> Result<()> {
        println!("The app is open. This is its log, and Ctrl+C stops it.\n");
        match device.kind {
            Kind::Simulator => {
                device::show_simulator(&device.id);
                let launch = ["simctl", "launch", "--console-pty"];
                let mut launch = xcrun(launch);
                launch.arg("--terminate-running-process");
                tools::show(launch.args([&device.id, &self.id]))
            }
            Kind::Iphone => {
                let launch = ["devicectl", "device", "process", "launch", "--console"];
                let mut launch = xcrun(launch);
                launch.args(["--terminate-existing", "--device"]);
                tools::show(launch.args([&device.id, &self.id])).context(NOT_OPENED)
            }
            _ => {
                self.open_android(&device.id, Reload::No)?;
                self.android_log(app, &device.id)
            }
        }
    }

    /// Shows the log of the app that is open.
    pub fn android_log(&self, app: &App, device: &str) -> Result<()> {
        let process = tools::text(adb(device)?.args(["shell", "pidof", &self.id]));
        let process = process
            .map_err(|_| anyhow::anyhow!("the app is not open. Open it on the device first"))?;
        // The logger of the app uses the name of its crate.
        let tag = format!("{}:V", app.package()?);
        tools::show(
            adb(device)?
                .args(["logcat", "-v", "tag", "--pid", process.trim()])
                .args([&tag, "AndroidRuntime:E", "*:W"]),
        )
    }
}

/// Shows a code, and the phone that scans it has hot reload.
fn wifi(app: App, options: &Run) -> Result<()> {
    let network = Network::new(options.host)?;
    let folder = app.folder.clone();
    let key = network.key.clone();
    everyrust_dev::run_with(&folder, Some(&key), move || {
        let shared = app.package().and_then(|name| {
            let (ios, android) = (app.ios_id().ok(), app.android_id().ok());
            network::share(name, &network, Offer::Connect { app, ios, android })
        });
        if let Err(error) = shared {
            eprintln!("Error: {error:#}");
            std::process::exit(1);
        }
        println!("\nThen change the code and save, and the phone shows it. Ctrl+C stops this.\n");
    })
}

fn web(app: &App, options: &Run) -> Result<()> {
    let port = options.port.unwrap_or(WEB_PORT);
    // Otherwise the browser would open what is there now. The server can listen on a port that a
    // program already uses for all addresses or for IPv6, so this also asks who answers.
    let ips: [IpAddr; 2] = [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()];
    let answers = ips.into_iter().any(|ip| {
        let address = (ip, port).into();
        TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok()
    });
    ensure!(
        !answers && TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok(),
        "another program uses port {port}. Stop it, or choose another one with --port"
    );
    if io::stdout().is_terminal() {
        thread::spawn(move || {
            while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err() {
                thread::sleep(Duration::from_millis(300));
            }
            open_browser(&format!("http://localhost:{port}"));
        });
    }
    let mut command = tools::cargo();
    command
        .args(["run", "--quiet", "--package", &app.web_package()?])
        .current_dir(&app.folder)
        .env("APP_ENV", options.mode.app_env())
        .args(["--", "--port", &port.to_string()]);
    if options.mode != Mode::Debug {
        command.arg("serve");
    }
    println!("Building for the web ({})", options.mode.gradle());
    tools::show(&mut command)
}

fn open_browser(address: &str) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // The address is in the terminal too.
    let _ = tools::output(Command::new(program).arg(address));
}
