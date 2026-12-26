//! Reads what comes after `everyrust run` and `everyrust build`.

use std::net::Ipv4Addr;

use anyhow::{Context, Result, bail, ensure};

/// Which build of the app. Each has its own file in the folder `env` of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Debug,
    Profile,
    Release,
}

impl Mode {
    /// The configuration in Xcode.
    pub const fn xcode(self) -> &'static str {
        match self {
            Self::Debug => "Debug",
            Self::Profile => "Profile",
            Self::Release => "Release",
        }
    }

    /// The build type in Gradle.
    pub const fn gradle(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Profile => "profile",
            Self::Release => "release",
        }
    }

    /// The variable `APP_ENV`, for the web. Xcode and Gradle set it themselves.
    pub const fn app_env(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Profile => "profile",
            Self::Release => "production",
        }
    }

    fn read(argument: &str) -> Option<Self> {
        match argument {
            "--debug" => Some(Self::Debug),
            "--profile" => Some(Self::Profile),
            "--release" => Some(Self::Release),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub device: Option<String>,
    pub mode: Mode,
    pub hot_reload: bool,
    /// For the web.
    pub port: Option<u16>,
    /// Show a code that a phone can scan.
    pub wifi: bool,
    /// The address of this computer in the network.
    pub host: Option<Ipv4Addr>,
}

impl Run {
    pub fn read(arguments: &[&str]) -> Result<Self> {
        let (mut device, mut mode, mut port) = (None, None, None);
        let (mut hot_reload, mut wifi, mut host) = (true, false, None);
        let mut arguments = arguments.iter().copied();
        while let Some(argument) = arguments.next() {
            match argument {
                "-d" | "--device" => {
                    let value = arguments.next();
                    let value = value.context("-d needs a device, such as `-d ios`")?;
                    ensure!(device.is_none(), "choose one device");
                    device = Some(value.into());
                }
                "--port" => {
                    let value = arguments.next().and_then(|value| value.parse().ok());
                    port = Some(value.context("--port needs a number, such as `--port 8081`")?);
                }
                "--no-hot-reload" => hot_reload = false,
                "--wifi" => wifi = true,
                "--host" => host = Some(read_host(arguments.next())?),
                _ => set_mode(&mut mode, argument)?,
            }
        }
        let mode = mode.unwrap_or(Mode::Debug);
        ensure!(
            !wifi || (device.is_none() && port.is_none() && hot_reload && mode == Mode::Debug),
            "--wifi is for hot reload on the phone that scans the code, so it has no device, port \
             or other mode. For a phone without it, use `everyrust build apk --profile --qr`"
        );
        Ok(Self {
            device,
            mode,
            // The other builds have nothing for development in them.
            hot_reload: hot_reload && mode == Mode::Debug,
            port,
            wifi,
            host,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Web,
    Ios,
    Ipa,
    Apk,
    AppBundle,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Build {
    pub product: Product,
    pub mode: Mode,
    pub simulator: bool,
    pub sign: bool,
    /// Show a code that a phone can scan to install the app.
    pub qr: bool,
    pub host: Option<Ipv4Addr>,
}

impl Build {
    pub fn read(arguments: &[&str]) -> Result<Self> {
        let Some((product, options)) = arguments.split_first() else {
            bail!("say what to build: web, ios, ipa, apk or appbundle");
        };
        let product = match *product {
            "web" => Product::Web,
            "ios" => Product::Ios,
            "ipa" => Product::Ipa,
            "apk" => Product::Apk,
            "appbundle" | "aab" => Product::AppBundle,
            other => bail!("can't build {other:?}. Use web, ios, ipa, apk or appbundle"),
        };
        let (mut mode, mut simulator, mut sign) = (None, false, true);
        let (mut qr, mut host) = (false, None);
        let mut options = options.iter();
        while let Some(option) = options.next() {
            match (*option, product) {
                ("--simulator", Product::Ios) => simulator = true,
                ("--no-codesign", Product::Ios | Product::Ipa) => sign = false,
                ("--qr", Product::Apk) => qr = true,
                ("--host", Product::Apk) => host = Some(read_host(options.next().copied())?),
                _ => set_mode(&mut mode, option)?,
            }
        }
        let mode = mode.unwrap_or(Mode::Release);
        ensure!(
            mode != Mode::Debug || product != Product::Web,
            "the debug version for the web is only for `everyrust run -d web`"
        );
        Ok(Self {
            product,
            mode,
            simulator,
            sign,
            qr,
            host,
        })
    }
}

/// The device and the file of `everyrust screenshot`.
pub fn screenshot<'a>(arguments: &[&'a str]) -> Result<(Option<&'a str>, Option<&'a str>)> {
    let (mut device, mut file) = (None, None);
    for pair in arguments.chunks(2) {
        match *pair {
            ["-d" | "--device", value] => device = Some(value),
            ["-o" | "--out", value] => file = Some(value),
            _ => bail!("use `everyrust screenshot -d <device> -o <file>`"),
        }
    }
    Ok((device, file))
}

fn read_host(value: Option<&str>) -> Result<Ipv4Addr> {
    value
        .and_then(|value| value.parse().ok())
        .context("--host needs the address of this computer, such as `--host 192.168.1.5`")
}

fn set_mode(mode: &mut Option<Mode>, argument: &str) -> Result<()> {
    let new = Mode::read(argument).with_context(|| {
        format!("could not understand {argument:?}. `everyrust --help` has all options")
    })?;
    ensure!(
        mode.is_none(),
        "choose one of --debug, --profile and --release"
    );
    *mode = Some(new);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_is_for_development_by_default() {
        let run = Run::read(&[]).unwrap();
        assert_eq!((run.mode, run.hot_reload), (Mode::Debug, true));
        let run = Run::read(&["-d", "iPhone 17", "--profile", "--port", "81"]).unwrap();
        assert_eq!(run.device.as_deref(), Some("iPhone 17"));
        assert_eq!(
            (run.mode, run.hot_reload, run.port),
            (Mode::Profile, false, Some(81))
        );
        assert!(!Run::read(&["--no-hot-reload"]).unwrap().hot_reload);
        for wrong in [
            &["-d"][..],
            &["--port", "x"],
            &["--fast"],
            &["--debug", "--release"],
            &["-d", "a", "-d", "b"],
            &["ios"],
        ] {
            assert!(Run::read(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_code_is_for_a_phone() {
        let run = Run::read(&["--wifi", "--host", "10.0.0.2"]).unwrap();
        assert!(run.wifi && run.host == Some(Ipv4Addr::new(10, 0, 0, 2)));
        assert!(Build::read(&["apk", "--profile", "--qr"]).unwrap().qr);
        for wrong in [
            &["--wifi", "-d", "ios"][..],
            &["--wifi", "--profile"],
            &["--wifi", "--no-hot-reload"],
            &["--host", "home"],
        ] {
            assert!(Run::read(wrong).is_err(), "{wrong:?}");
        }
        assert!(Build::read(&["ipa", "--qr"]).is_err());
    }

    #[test]
    fn a_screenshot_has_a_device_and_a_file() {
        let both = screenshot(&["-o", "a.png", "-d", "ios"]).unwrap();
        assert_eq!(both, (Some("ios"), Some("a.png")));
        assert_eq!(screenshot(&[]).unwrap(), (None, None));
        assert!(screenshot(&["-o"]).is_err() && screenshot(&["a.png"]).is_err());
    }

    #[test]
    fn build_is_for_users_by_default() {
        let build = Build::read(&["aab"]).unwrap();
        assert_eq!(
            (build.product, build.mode),
            (Product::AppBundle, Mode::Release)
        );
        let build = Build::read(&["ios", "--simulator", "--debug"]).unwrap();
        assert!(build.simulator && build.mode == Mode::Debug);
        assert!(!Build::read(&["ipa", "--no-codesign"]).unwrap().sign);
        for wrong in [
            &[][..],
            &["windows"],
            &["apk", "--simulator"],
            &["web", "--debug"],
            &["apk", "--no-codesign"],
        ] {
            assert!(Build::read(wrong).is_err(), "{wrong:?}");
        }
    }
}
