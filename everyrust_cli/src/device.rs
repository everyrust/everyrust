//! Finds what an app can run on, and starts simulators and emulators.

use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::tools::{self, xcrun};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Simulator,
    Iphone,
    Emulator,
    AndroidPhone,
    Web,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Simulator => "iOS simulator",
            Self::Iphone => "iOS device",
            Self::Emulator => "Android emulator",
            Self::AndroidPhone => "Android device",
            Self::Web => "browser",
        }
    }

    pub const fn is_ios(self) -> bool {
        matches!(self, Self::Simulator | Self::Iphone)
    }

    pub const fn is_android(self) -> bool {
        matches!(self, Self::Emulator | Self::AndroidPhone)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    /// It can be used now. If not, it is a simulator or emulator that has to start first.
    pub is_running: bool,
}

/// Everything that was found.
#[derive(Default)]
pub struct Found {
    pub devices: Vec<Device>,
    /// Devices that need something from the user, such as a cable.
    pub notes: Vec<String>,
}

impl Found {
    pub fn running(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|device| device.is_running)
    }
}

pub fn find() -> Found {
    // Each of these takes a second or more.
    let mut found = Found::default();
    let parts = thread::scope(|scope| {
        [
            scope.spawn(simulators),
            scope.spawn(iphones),
            scope.spawn(android),
        ]
        .map(|part| part.join().unwrap_or_default())
    });
    for part in parts {
        found.devices.extend(part.devices);
        found.notes.extend(part.notes);
    }
    found.devices.push(Device {
        kind: Kind::Web,
        id: "web".into(),
        name: "Browser".into(),
        is_running: true,
    });
    found
}

fn simulators() -> Found {
    if !tools::exists("xcrun") {
        return Found::default();
    }
    let list = tools::text(&mut xcrun([
        "simctl",
        "list",
        "devices",
        "available",
        "--json",
    ]));
    let list = list.ok().and_then(|list| serde_json::from_str(&list).ok());
    Found {
        devices: list.as_ref().map(read_simulators).unwrap_or_default(),
        notes: Vec::new(),
    }
}

/// The newest iOS comes first.
fn read_simulators(list: &Value) -> Vec<Device> {
    let Some(runtimes) = list["devices"].as_object() else {
        return Vec::new();
    };
    let mut runtimes: Vec<_> = runtimes
        .iter()
        .filter_map(|(name, devices)| {
            let version = name.rsplit_once("SimRuntime.iOS-")?.1;
            let version: Vec<u32> = version.split('-').flat_map(str::parse).collect();
            Some((version, devices.as_array()?))
        })
        .collect();
    runtimes.sort_by(|a, b| b.0.cmp(&a.0));
    let devices = runtimes.into_iter().flat_map(|(_, devices)| devices);
    devices
        .filter_map(|device| {
            Some(Device {
                kind: Kind::Simulator,
                id: device["udid"].as_str()?.into(),
                name: device["name"].as_str()?.into(),
                is_running: device["state"] == "Booted",
            })
        })
        .collect()
}

fn iphones() -> Found {
    if !tools::exists("xcrun") {
        return Found::default();
    }
    // It writes JSON only into a file.
    let file = env::temp_dir().join(format!("everyrust-devices-{}.json", std::process::id()));
    let mut command = xcrun(["devicectl", "list", "devices", "--timeout", "5"]);
    let _ = tools::output(command.arg("--json-output").arg(&file));
    let list = fs::read(&file).ok();
    let _ = fs::remove_file(&file);
    let list = list.and_then(|list| serde_json::from_slice(&list).ok());
    list.as_ref().map(read_iphones).unwrap_or_default()
}

fn read_iphones(list: &Value) -> Found {
    let mut found = Found::default();
    for device in list["result"]["devices"].as_array().into_iter().flatten() {
        let hardware = &device["hardwareProperties"];
        let connection = &device["connectionProperties"];
        // Simulators are in this list too. It is not said for a device that was not seen lately.
        if hardware["reality"] == "simulated" || hardware["platform"] != "iOS" {
            continue;
        }
        let name = device["deviceProperties"]["name"].as_str();
        let (Some(name), Some(id)) = (name, hardware["udid"].as_str()) else {
            continue;
        };
        if connection["pairingState"] != "paired" {
            let note = format!("{name}: unlock it, and trust this computer");
            found.notes.push(note);
        } else if connection["tunnelState"] == "unavailable" {
            let note = format!("{name}: not connected. Use a cable, and unlock it");
            found.notes.push(note);
        } else {
            // `developerModeStatus` can stay "disabled" after the user turned it on, so it doesn't
            // stop the phone here. If it is really off, the install says so.
            found.devices.push(Device {
                kind: Kind::Iphone,
                id: id.into(),
                name: name.into(),
                is_running: true,
            });
        }
    }
    found
}

pub fn adb(device: &str) -> Result<Command> {
    let mut adb = Command::new(everyrust_dev::adb()?);
    adb.args(["-s", device]);
    Ok(adb)
}

fn android() -> Found {
    let Ok(adb_path) = everyrust_dev::adb() else {
        return Found::default();
    };
    let list = tools::text(Command::new(adb_path).args(["devices", "-l"]));
    let mut found = read_android(&list.unwrap_or_default());
    for device in &mut found.devices {
        if device.kind == Kind::Emulator
            && let Some(name) = avd_name(&device.id)
        {
            device.name = name;
        }
    }
    for name in avds() {
        if !found.devices.iter().any(|device| device.name == name) {
            found.devices.push(Device {
                kind: Kind::Emulator,
                id: name.clone(),
                name,
                is_running: false,
            });
        }
    }
    found
}

fn read_android(list: &str) -> Found {
    let mut found = Found::default();
    for line in list.lines().skip(1) {
        let mut words = line.split_whitespace();
        let (Some(id), Some(state)) = (words.next(), words.next()) else {
            continue;
        };
        let model = words.find_map(|word| word.strip_prefix("model:"));
        let name = model.map_or_else(|| id.into(), |model| model.replace('_', " "));
        match state {
            "device" => found.devices.push(Device {
                kind: if id.starts_with("emulator-") {
                    Kind::Emulator
                } else {
                    Kind::AndroidPhone
                },
                id: id.into(),
                name,
                is_running: true,
            }),
            "unauthorized" => found.notes.push(format!(
                "{name}: unlock it, and allow USB debugging for this computer"
            )),
            "offline" => {
                let note = format!("{name}: does not answer yet. Try again in a moment");
                found.notes.push(note);
            }
            _ => {}
        }
    }
    found
}

fn avd_name(id: &str) -> Option<String> {
    let text = tools::text(adb(id).ok()?.args(["emu", "avd", "name"])).ok()?;
    let name = text.lines().next()?.trim();
    (!name.is_empty()).then(|| name.into())
}

fn avds() -> Vec<String> {
    let Some(emulator) = tools::emulator() else {
        return Vec::new();
    };
    let list = tools::text(Command::new(emulator).arg("-list-avds"));
    let list = list.unwrap_or_default();
    // It can write messages between the names, which have no spaces.
    let names = list.lines().map(str::trim);
    let names = names.filter(|name| !name.is_empty() && !name.contains([' ', '|']));
    names.map(Into::into).collect()
}

/// `everyrust devices`
pub fn list() {
    let found = find();
    println!("Ready to use with `everyrust run -d <id or name>`:\n");
    println!("{}", table(found.running()));
    for note in &found.notes {
        println!("Not ready: {note}");
    }
    if found.devices.iter().any(|device| !device.is_running) {
        println!("`everyrust emulators` shows the simulators and emulators that you can start.");
    }
}

/// `everyrust emulators`
pub fn list_emulators() {
    let found = find();
    let virtual_devices = found
        .devices
        .iter()
        .filter(|device| matches!(device.kind, Kind::Simulator | Kind::Emulator));
    println!("Start one with `everyrust emulators --launch <id or name>`:\n");
    println!("{}", table(virtual_devices));
}

fn table<'a>(devices: impl Iterator<Item = &'a Device>) -> String {
    let rows: Vec<[&str; 4]> = devices
        .map(|device| {
            let state = if device.is_running {
                "running"
            } else {
                "stopped"
            };
            [&device.name, device.kind.label(), state, &device.id]
        })
        .collect();
    let width = |column: usize| {
        let widths = rows.iter().map(|row| row[column].chars().count());
        widths.max().unwrap_or_default()
    };
    let widths = [width(0), width(1), width(2)];
    let mut table = String::new();
    for [name, kind, state, id] in &rows {
        let [a, b, c] = widths;
        table += "  ";
        table += &[
            format!("{name:a$}"),
            format!("{kind:b$}"),
            format!("{state:c$}"),
            (*id).into(),
        ]
        .join("  ");
        table.push('\n');
    }
    table
}

/// `everyrust emulators --launch <name>`
pub fn launch(wanted: &str) -> Result<()> {
    let found = find();
    let device = matching(&found.devices, wanted)?;
    ensure!(
        matches!(device.kind, Kind::Simulator | Kind::Emulator),
        "{} is not a simulator or an emulator",
        device.name
    );
    if device.is_running {
        println!("{} is running already", device.name);
        return Ok(());
    }
    start(device).map(|_| ())
}

/// The device for `everyrust run`. It is running when this returns.
pub fn choose(wanted: Option<&str>) -> Result<Device> {
    let found = find();
    // A phone that is not ready is said also with `-d`, as otherwise `-d ios` would quietly take
    // a simulator instead of it.
    for note in &found.notes {
        println!("Not ready: {note}");
    }
    let device = if let Some(wanted) = wanted {
        matching(&found.devices, wanted)?
    } else {
        let running: Vec<_> = found.running().collect();
        match running[..] {
            // The browser is always there, so it is last.
            [web] => {
                println!("No phone, simulator or emulator is running, so this uses the browser.");
                println!("For another one, use `-d ios` or `-d android`.");
                web
            }
            [device, _] => device,
            _ => ask(&running)?,
        }
    };
    if device.is_running {
        Ok(device.clone())
    } else {
        start(device)
    }
}

fn ask<'a>(devices: &[&'a Device]) -> Result<&'a Device> {
    let list = table(devices.iter().copied());
    ensure!(
        io::stdin().is_terminal(),
        "there is more than one device. Choose one with -d <id or name>:\n\n{list}"
    );
    println!("Where should the app run?\n");
    for (index, line) in list.lines().enumerate() {
        println!("{:>3}{line}", index + 1);
    }
    loop {
        print!("\nNumber: ");
        io::stdout().flush()?;
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer)? == 0 {
            bail!("no device was chosen");
        }
        let number = answer.trim().parse::<usize>().ok();
        let index = number.and_then(|number| number.checked_sub(1));
        if let Some(device) = index.and_then(|index| devices.get(index)) {
            return Ok(device);
        }
        println!("Write a number from 1 to {}", devices.len());
    }
}

/// Whether `wanted`, as for `-d`, is the browser.
pub fn is_web(wanted: Option<&str>) -> bool {
    wanted.is_some_and(|wanted| matches!(&*wanted.to_lowercase(), "web" | "browser" | "chrome"))
}

/// `wanted` is a platform, an id, or a name or its beginning.
fn matching<'a>(devices: &'a [Device], wanted: &str) -> Result<&'a Device> {
    let lower = wanted.to_lowercase();
    // One that is running comes first, then a real iPhone before a simulator, and then a phone
    // before a tablet.
    let best = |is_right: &dyn Fn(&Device) -> bool| {
        let devices = devices.iter().filter(|device| is_right(device));
        devices.min_by_key(|device| {
            (
                !device.is_running,
                device.kind != Kind::Iphone,
                !device.name.starts_with("iPhone"),
            )
        })
    };
    let platform = match &*lower {
        "ios" => Some(best(&|device| device.kind.is_ios())),
        "android" => Some(best(&|device| device.kind.is_android())),
        _ if is_web(Some(wanted)) => Some(best(&|device| device.kind == Kind::Web)),
        _ => None,
    };
    if let Some(device) = platform {
        return device.with_context(|| {
            format!(
                "there is nothing to run on for {lower}. `everyrust doctor` says what is missing"
            )
        });
    }
    if let Some(device) = devices
        .iter()
        .find(|device| device.id.to_lowercase() == lower)
        .or_else(|| best(&|device| device.name.to_lowercase() == lower))
    {
        return Ok(device);
    }
    let similar: Vec<_> = devices
        .iter()
        .filter(|device| {
            device.name.to_lowercase().starts_with(&lower)
                || device.id.to_lowercase().starts_with(&lower)
        })
        .collect();
    match similar[..] {
        [device] => Ok(device),
        [] => bail!("there is no device {wanted:?}. `everyrust devices` shows them"),
        _ => bail!(
            "{wanted:?} can be more than one device:\n\n{}",
            table(similar.iter().copied())
        ),
    }
}

fn start(device: &Device) -> Result<Device> {
    println!("Starting the {} {}", device.kind.label(), device.name);
    match device.kind {
        Kind::Simulator => {
            tools::text(&mut xcrun(["simctl", "boot", &device.id]))?;
            // Waits until it can be used.
            tools::text(&mut xcrun(["simctl", "bootstatus", &device.id]))?;
            show_simulator(&device.id);
            Ok(Device {
                is_running: true,
                ..device.clone()
            })
        }
        Kind::Emulator => start_emulator(&device.name),
        _ => bail!("{} can't be started from here", device.name),
    }
}

/// Without this, a simulator that was just started has no window.
pub fn show_simulator(id: &str) {
    let mut open = Command::new("open");
    open.args(["-a", "Simulator", "--args", "-CurrentDeviceUDID", id]);
    let _ = tools::output(&mut open);
}

fn start_emulator(name: &str) -> Result<Device> {
    let emulator = tools::emulator().context("the Android SDK has no emulator")?;
    let mut command = Command::new(emulator);
    command
        .args(["-avd", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Ctrl+C is for this command, and the emulator stays open.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut process = command.spawn().context("could not start the emulator")?;

    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(240) {
        thread::sleep(Duration::from_secs(2));
        if let Some(status) = process.try_wait()? {
            ensure!(status.success(), "the emulator {name} did not start");
        }
        let list = tools::text(Command::new(everyrust_dev::adb()?).args(["devices", "-l"]));
        let running = read_android(&list.unwrap_or_default()).devices;
        let device = running.into_iter().find(|device| {
            device.kind == Kind::Emulator && avd_name(&device.id).as_deref() == Some(name)
        });
        let Some(device) = device else { continue };
        let is_ready =
            tools::text(adb(&device.id)?.args(["shell", "getprop", "sys.boot_completed"]));
        if is_ready.is_ok_and(|ready| ready.trim() == "1") {
            return Ok(Device {
                name: name.into(),
                ..device
            });
        }
    }
    bail!("the emulator {name} is not ready after 4 minutes")
}

/// Is `path` there, and not only a link to something else?
pub fn is_own_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|data| data.is_dir())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn device(kind: Kind, id: &str, name: &str, is_running: bool) -> Device {
        Device {
            kind,
            id: id.into(),
            name: name.into(),
            is_running,
        }
    }

    #[test]
    fn reads_simulators_with_the_newest_system_first() {
        let list = json!({ "devices": {
            "com.apple.CoreSimulator.SimRuntime.iOS-9-3": [
                { "udid": "A", "name": "iPhone 6", "state": "Shutdown" }],
            "com.apple.CoreSimulator.SimRuntime.watchOS-11-0": [
                { "udid": "W", "name": "Watch", "state": "Booted" }],
            "com.apple.CoreSimulator.SimRuntime.iOS-18-1": [
                { "udid": "B", "name": "iPhone 16", "state": "Booted" }],
        } });
        let expected = [
            device(Kind::Simulator, "B", "iPhone 16", true),
            device(Kind::Simulator, "A", "iPhone 6", false),
        ];
        assert_eq!(read_simulators(&list), expected);
    }

    #[test]
    fn says_what_an_iphone_needs() {
        let phone = |name: &str, tunnel: &str, pairing: &str, mode: &str| {
            json!({
                "deviceProperties": { "name": name, "developerModeStatus": mode },
                "hardwareProperties": { "platform": "iOS", "reality": "physical", "udid": name },
                "connectionProperties": { "tunnelState": tunnel, "pairingState": pairing },
            })
        };
        let mut simulator = phone("Simulator", "connected", "paired", "enabled");
        simulator["hardwareProperties"]["reality"] = "simulated".into();
        let list = json!({ "result": { "devices": [
            phone("Ready", "disconnected", "paired", "enabled"),
            phone("Away", "unavailable", "paired", "enabled"),
            phone("New", "disconnected", "unpaired", "enabled"),
            phone("Locked", "connected", "paired", "disabled"),
            simulator,
        ] } });
        let found = read_iphones(&list);
        // A phone that says Developer Mode is off is still used, as that can be out of date.
        assert_eq!(
            found.devices,
            [
                device(Kind::Iphone, "Ready", "Ready", true),
                device(Kind::Iphone, "Locked", "Locked", true),
            ]
        );
        let notes = found.notes.join("\n");
        assert_eq!(found.notes.len(), 2, "{notes}");
        assert!(notes.contains("Away: not connected") && notes.contains("New: unlock"));
    }

    #[test]
    fn reads_android_devices() {
        let found = read_android(
            "List of devices attached\n\
             emulator-5554          device product:sdk model:sdk_gphone64 transport_id:1\n\
             R5CT                   device usb:1-1 product:a model:SM_A366B transport_id:2\n\
             0A1B                   unauthorized usb:1-2 transport_id:3\n\n",
        );
        let expected = [
            device(Kind::Emulator, "emulator-5554", "sdk gphone64", true),
            device(Kind::AndroidPhone, "R5CT", "SM A366B", true),
        ];
        assert_eq!(found.devices, expected);
        assert!(found.notes[0].contains("allow USB debugging"));
    }

    #[test]
    fn finds_the_device_that_is_meant() {
        let devices = [
            device(Kind::Simulator, "S1", "iPad Air", false),
            device(Kind::Simulator, "S2", "iPhone 17", false),
            device(Kind::Simulator, "S3", "iPhone 17 Pro", false),
            device(Kind::Emulator, "emulator-5554", "Pixel_9", true),
            device(Kind::Web, "web", "Browser", true),
        ];
        let id = |wanted: &str| matching(&devices, wanted).map(|device| &*device.id).ok();
        // Nothing for iOS is running, and a phone comes before a tablet.
        assert_eq!(id("ios"), Some("S2"));
        // A real iPhone comes before a simulator that runs too.
        let with_phone = [
            device(Kind::Simulator, "S4", "iPhone 18 Pro", true),
            device(Kind::Iphone, "P1", "iPhone", true),
        ];
        assert_eq!(
            matching(&with_phone, "ios").map(|device| &*device.id).ok(),
            Some("P1")
        );
        assert_eq!(id("android"), Some("emulator-5554"));
        assert_eq!(id("chrome"), Some("web"));
        assert!(is_web(Some("Browser")) && is_web(Some("web")));
        assert!(!is_web(Some("ios")) && !is_web(None));
        assert_eq!(id("s3"), Some("S3"));
        // The whole name is meant, although another one starts with it.
        assert_eq!(id("iphone 17"), Some("S2"));
        assert_eq!(id("ipad"), Some("S1"));
        assert_eq!(id("iphone"), None);
        assert_eq!(id("windows"), None);
        assert!(matching(&devices[..3], "android").is_err());
    }
}
