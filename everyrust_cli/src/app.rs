//! The app that a command is used in, and how each platform builds it.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::{
    arguments::Mode,
    tools::{self, java_home},
};

#[derive(Clone)]
pub struct App {
    pub folder: PathBuf,
}

/// What Xcode builds for.
#[derive(Clone, Copy)]
pub enum Ios<'a> {
    /// One simulator, or any.
    Simulator(Option<&'a str>),
    /// One device, or any.
    Device(Option<&'a str>),
    /// Any device, but it can't be installed.
    Unsigned,
}

pub struct Apk {
    pub file: PathBuf,
    pub id: String,
}

impl App {
    pub fn find(here: &Path) -> Result<Self> {
        let folder = here
            .ancestors()
            .find(|folder| folder.join("web/Cargo.toml").is_file())
            .context("this is not the folder of an app. Use `everyrust new` to make one")?;
        Ok(Self {
            folder: folder.into(),
        })
    }

    /// Where a build writes what it says.
    fn log(&self, name: &str) -> PathBuf {
        self.folder.join(format!("target/everyrust/{name}.log"))
    }

    /// The package that builds and serves the app for browsers.
    pub fn web_package(&self) -> Result<String> {
        let manifest = fs::read_to_string(self.folder.join("web/Cargo.toml"))?;
        value(&manifest, "name =").context("web/Cargo.toml has no name")
    }

    /// The crate of the app. Older apps have it in `shared`.
    pub fn crate_folder(&self) -> PathBuf {
        let shared = self.folder.join("shared");
        if shared.join("Cargo.toml").is_file() {
            shared
        } else {
            self.folder.clone()
        }
    }

    pub fn package(&self) -> Result<String> {
        let manifest = fs::read_to_string(self.crate_folder().join("Cargo.toml"))?;
        value(&manifest, "name =").context("the Cargo.toml of the app has no name")
    }

    pub fn ios_id(&self) -> Result<String> {
        let project = fs::read_to_string(self.folder.join("apple/project.yml"))
            .context("there is no iOS app")?;
        value(&project, "PRODUCT_BUNDLE_IDENTIFIER:")
            .context("apple/project.yml has no PRODUCT_BUNDLE_IDENTIFIER")
    }

    pub fn android_id(&self) -> Result<String> {
        let project = fs::read_to_string(self.folder.join("android/app/build.gradle.kts"))
            .context("there is no Android app")?;
        value(&project, "applicationId =").context("build.gradle.kts has no applicationId")
    }

    /// The Xcode project and its scheme have the same name.
    fn xcode_project(&self) -> Result<String> {
        let file = self.folder.join("apple/project.yml");
        let project = fs::read_to_string(&file)
            .with_context(|| format!("there is no iOS app: could not read {}", file.display()))?;
        value(&project, "name:").context("apple/project.yml has no name")
    }

    fn ios_folder(&self) -> PathBuf {
        self.folder.join("target/ios")
    }

    /// Builds for iOS, and gives the `.app`.
    pub fn build_ios(&self, mode: Mode, target: Ios) -> Result<PathBuf> {
        let mut command = self.xcodebuild(mode)?;
        let destination = match target {
            Ios::Simulator(Some(id)) | Ios::Device(Some(id)) => format!("id={id}"),
            Ios::Simulator(None) => "generic/platform=iOS Simulator".into(),
            Ios::Device(None) | Ios::Unsigned => "generic/platform=iOS".into(),
        };
        command.args(["-destination", &destination]);
        self.sign(&mut command, target)?;
        command.arg("build");
        let what = format!("Building for iOS ({})", mode.gradle());
        tools::build(&what, &mut command, &self.log("ios"))?;

        let system = if matches!(target, Ios::Simulator(_)) {
            "iphonesimulator"
        } else {
            "iphoneos"
        };
        let products = self
            .ios_folder()
            .join(format!("Build/Products/{}-{system}", mode.xcode()));
        file_with(&products, "app")
    }

    /// Builds a file for the App Store and `TestFlight`, or without a signature, an archive.
    pub fn build_ipa(&self, mode: Mode, sign: bool) -> Result<PathBuf> {
        let archive = self
            .ios_folder()
            .join(format!("{}.xcarchive", self.xcode_project()?));
        let mut command = self.xcodebuild(mode)?;
        command.args(["-destination", "generic/platform=iOS"]);
        let target = if sign {
            Ios::Device(None)
        } else {
            Ios::Unsigned
        };
        self.sign(&mut command, target)?;
        command.arg("-archivePath").arg(&archive).arg("archive");
        let what = format!("Building for iOS ({})", mode.gradle());
        tools::build(&what, &mut command, &self.log("ios"))?;
        if !sign {
            return Ok(archive);
        }

        let options = self.ios_folder().join("export.plist");
        fs::write(&options, EXPORT)?;
        let folder = self.ios_folder().join("ipa");
        let mut command = Command::new("xcodebuild");
        command
            .args(["-exportArchive", "-allowProvisioningUpdates"])
            .arg("-archivePath")
            .arg(&archive)
            .arg("-exportPath")
            .arg(&folder)
            .arg("-exportOptionsPlist")
            .arg(&options);
        tools::build("Making the .ipa", &mut command, &self.log("ipa"))?;
        file_with(&folder, "ipa")
    }

    /// Makes the Xcode project, and gives the command with the options for each build.
    fn xcodebuild(&self, mode: Mode) -> Result<Command> {
        let project = self.xcode_project()?;
        ensure!(
            tools::exists("xcodebuild"),
            "iOS needs Xcode, which is only for macOS. `everyrust doctor` says more"
        );
        ensure!(
            tools::exists("xcodegen"),
            "iOS needs `xcodegen`. Install it with `brew install xcodegen`"
        );
        // The project is not in Git, and `project.yml` can have changes.
        let apple = self.folder.join("apple");
        tools::text(Command::new("xcodegen").current_dir(&apple))?;
        let mut command = Command::new("xcodebuild");
        command
            .arg("-project")
            .arg(apple.join(format!("{project}.xcodeproj")))
            .args(["-scheme", &project, "-configuration", mode.xcode()])
            .arg("-derivedDataPath")
            .arg(self.ios_folder());
        Ok(command)
    }

    fn sign(&self, command: &mut Command, target: Ios) -> Result<()> {
        match target {
            Ios::Simulator(_) => {}
            Ios::Unsigned => {
                command.arg("CODE_SIGNING_ALLOWED=NO");
            }
            Ios::Device(_) => {
                let project = fs::read_to_string(self.folder.join("apple/project.yml"))?;
                ensure!(
                    value(&project, "DEVELOPMENT_TEAM:").is_some(),
                    "an app for an iPhone needs your team at Apple. A free Apple Account has one \
                     too:\n\n\
                     1. Sign in, in Xcode: Settings, Accounts.\n\
                     2. In apple/project.yml, under PRODUCT_BUNDLE_IDENTIFIER, add the id of the \
                     team:\n\n      DEVELOPMENT_TEAM: ABCDE12345\n\n\
                     https://developer.apple.com/account shows the id, under Membership details. \
                     Without a team, use a simulator"
                );
                command.arg("-allowProvisioningUpdates");
            }
        }
        Ok(())
    }

    pub fn build_apk(&self, mode: Mode) -> Result<Apk> {
        self.gradle("assemble", mode)?;
        let folder = self
            .folder
            .join("android/app/build/outputs/apk")
            .join(mode.gradle());
        let data = fs::read(folder.join("output-metadata.json")).context("Gradle made no .apk")?;
        let data: Value = serde_json::from_slice(&data)?;
        let file = data["elements"][0]["outputFile"].as_str();
        let (Some(id), Some(file)) = (data["applicationId"].as_str(), file) else {
            bail!("could not read what Gradle made");
        };
        Ok(Apk {
            file: folder.join(file),
            id: id.into(),
        })
    }

    pub fn build_app_bundle(&self, mode: Mode) -> Result<PathBuf> {
        self.gradle("bundle", mode)?;
        let folder = self
            .folder
            .join("android/app/build/outputs/bundle")
            .join(mode.gradle());
        file_with(&folder, "aab")
    }

    fn gradle(&self, task: &str, mode: Mode) -> Result<()> {
        let android = self.folder.join("android");
        let name = if cfg!(windows) {
            "gradlew.bat"
        } else {
            "gradlew"
        };
        let gradlew = android.join(name);
        ensure!(
            gradlew.is_file(),
            "there is no Android app: {} is missing",
            gradlew.display()
        );
        let sdk = tools::android_sdk().context(
            "Android needs its SDK. Install Android Studio. `everyrust doctor` says more",
        )?;
        let (first, rest) = mode.gradle().split_at(1);
        let mut command = Command::new(gradlew);
        command
            .arg(format!(":app:{task}{}{rest}", first.to_uppercase()))
            .arg("--console=plain")
            .current_dir(android)
            .env("ANDROID_HOME", sdk);
        if let Some(java) = java_home() {
            command.env("JAVA_HOME", java);
        }
        let what = format!("Building for Android ({})", mode.gradle());
        tools::build(&what, &mut command, &self.log("android"))
    }
}

/// For the App Store and `TestFlight`. Xcode chooses the profile.
const EXPORT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key>
    <string>app-store-connect</string>
    <key>signingStyle</key>
    <string>automatic</string>
</dict>
</plist>
"#;

/// The value after the first line that starts with `key`, in TOML or YAML.
fn value(text: &str, key: &str) -> Option<String> {
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(key))?;
    let value = line.split(" #").next()?.trim().trim_matches('"');
    (!value.is_empty()).then(|| value.into())
}

/// The newest, because an older build, such as of an app with another name, can be there too.
fn file_with(folder: &Path, extension: &str) -> Result<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .filter(|file| file.path().extension().is_some_and(|end| end == extension))
        .max_by_key(|file| file.metadata().and_then(|data| data.modified()).ok())
        .map(|file| file.path())
        .with_context(|| format!("the build made no .{extension} in {}", folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_from_the_projects() {
        let project = "name: \"MyApp\"\n  settings:\n    DEVELOPMENT_TEAM: ABC # mine\n";
        assert_eq!(value(project, "name:").as_deref(), Some("MyApp"));
        assert_eq!(value(project, "DEVELOPMENT_TEAM:").as_deref(), Some("ABC"));
        let without = "# DEVELOPMENT_TEAM: ABC\nDEVELOPMENT_TEAM: \"\"\n";
        assert_eq!(value(without, "DEVELOPMENT_TEAM:"), None);
        let manifest = "[package]\nname = \"my_app_web\"\n";
        assert_eq!(value(manifest, "name =").as_deref(), Some("my_app_web"));
    }
}
