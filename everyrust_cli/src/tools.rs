//! Starts the tools of each platform.

use std::{
    env,
    ffi::OsStr,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::Instant,
};

use anyhow::{Context, Result, bail, ensure};

/// The first version that Gradle needs here.
const JAVA: u32 = 21;

/// Is there such a program in the `PATH`?
pub fn exists(program: &str) -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path).any(|folder| folder.join(program).is_file())
}

/// What the program says, if it goes well.
pub fn text(command: &mut Command) -> Result<String> {
    let output = output(command)?;
    ensure!(output.status.success(), "{}", problem(command, &output));
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn output(command: &mut Command) -> Result<Output> {
    let name = name(command);
    command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("could not start {name}"))
}

fn problem(command: &Command, output: &Output) -> String {
    let text = [&output.stderr[..], &output.stdout[..]].concat();
    let text = String::from_utf8_lossy(&text);
    format!("{} failed: {}", name(command), text.trim())
}

/// Runs the program in this terminal.
pub fn show(command: &mut Command) -> Result<()> {
    let name = name(command);
    let status = command
        .status()
        .with_context(|| format!("could not start {name}"))?;
    ensure!(status.success(), "{name} failed");
    Ok(())
}

fn name(command: &Command) -> String {
    let program = Path::new(command.get_program());
    let name = program.file_name().unwrap_or(program.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Runs a long build. Xcode and Gradle say very much, so that goes into the file `log`, and only
/// the errors are shown.
pub fn build(what: &str, command: &mut Command, log: &Path) -> Result<()> {
    print!("{what} ... ");
    io::stdout().flush()?;
    let start = Instant::now();
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder)?;
    }
    let file =
        File::create(log).with_context(|| format!("could not write to {}", log.display()))?;
    let name = name(command);
    let status = command
        .stdin(Stdio::null())
        .stderr(file.try_clone()?)
        .stdout(file)
        .status()
        .with_context(|| format!("could not start {name}"))?;
    if status.success() {
        println!("{:.0} s", start.elapsed().as_secs_f32());
        return Ok(());
    }
    println!("failed");
    let text = fs::read(log)?;
    let errors = errors(&String::from_utf8_lossy(&text));
    bail!(
        "{errors}\n\nEverything that {name} said is in {}",
        log.display()
    );
}

/// The interesting lines of a long log: from each error on, a few lines.
fn errors(log: &str) -> String {
    let is_error = |line: &str| {
        let line = line.trim_start();
        line.starts_with("error")
            || line.starts_with("e: ")
            || line.contains(": error:")
            || line.starts_with("* What went wrong")
    };
    // What the tools say after an error that is no help here.
    let is_noise = |line: &&str| {
        let line = line.trim_start();
        ["Prune", "* Try:", "> Run with", "note: Run script"]
            .iter()
            .any(|start| line.starts_with(start))
    };
    let lines: Vec<&str> = log.lines().filter(|line| !is_noise(line)).collect();
    let mut shown: Vec<&str> = Vec::new();
    let mut left = 0;
    for line in &lines {
        if is_error(line) {
            left = 8;
        }
        // Xcode says the same error more than once.
        let is_empty = |line: &str| line.trim().is_empty();
        let is_new = if is_empty(line) {
            shown.last().is_some_and(|last| !is_empty(last))
        } else {
            !shown.contains(line)
        };
        if left > 0 && is_new {
            shown.push(line);
        }
        left = usize::saturating_sub(left, 1);
        if shown.len() >= 60 {
            break;
        }
    }
    if shown.is_empty() {
        shown = lines[lines.len().saturating_sub(20)..].to_vec();
    }
    shown.join("\n").trim().to_owned()
}

pub fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

pub fn xcrun<A: AsRef<OsStr>>(arguments: impl IntoIterator<Item = A>) -> Command {
    let mut command = Command::new("xcrun");
    command.args(arguments);
    command
}

/// The folder of the Android SDK.
pub fn android_sdk() -> Option<PathBuf> {
    let adb = everyrust_dev::adb().ok()?;
    Some(adb.parent()?.parent()?.into())
}

/// The one in `build.gradle.kts` of an app.
pub const NDK: &str = "28.2.13676358";

pub fn ndk() -> Option<PathBuf> {
    let ndk = android_sdk()?.join("ndk").join(NDK);
    ndk.is_dir().then_some(ndk)
}

pub fn emulator() -> Option<PathBuf> {
    let name = format!("emulator{}", env::consts::EXE_SUFFIX);
    let emulator = android_sdk()?.join("emulator").join(name);
    emulator.is_file().then_some(emulator)
}

/// A folder for `JAVA_HOME`. Many computers have an older Java too, so it looks at the version.
pub fn java_home() -> Option<PathBuf> {
    let studio = "/Applications/Android Studio.app/Contents/jbr/Contents/Home";
    let own = env::var_os("JAVA_HOME").map(PathBuf::from);
    let system = text(Command::new("/usr/libexec/java_home").args(["-v", "21+"]));
    let system = system.ok().map(|path| PathBuf::from(path.trim()));
    let brew = [
        "/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home",
        "/usr/lib/jvm/java-21-openjdk-amd64",
        "/usr/lib/jvm/java-21-openjdk",
        "/opt/android-studio/jbr",
        studio,
    ];
    own.into_iter()
        .chain(system)
        .chain(brew.map(PathBuf::from))
        .find(|home| {
            let release = fs::read_to_string(home.join("release"));
            release.is_ok_and(|release| java_version(&release) >= Some(JAVA))
        })
}

/// From the file `release` of a JDK.
fn java_version(release: &str) -> Option<u32> {
    let version = release
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))?;
    version.trim_matches('"').split('.').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_becomes_its_errors() {
        let mut log = "compiling\n".repeat(50);
        log += "error[E0425]: cannot find value `x`\n --> src/app.rs:3:5\n";
        log += &"\nlinking".repeat(20);
        let short = errors(&log);
        assert!(short.starts_with("error[E0425]"), "{short}");
        assert!(short.contains("src/app.rs:3:5"));
        assert!(!short.contains("compiling"));
        // Without an error that it knows, it shows the end.
        assert_eq!(errors("a\nb"), "a\nb");
    }

    #[test]
    fn reads_the_version_of_java() {
        assert_eq!(java_version("A=\"1\"\nJAVA_VERSION=\"21.0.4\"\n"), Some(21));
        assert_eq!(java_version("JAVA_VERSION=\"1.8.0_402\"\n"), Some(1));
        assert_eq!(java_version(""), None);
    }
}
