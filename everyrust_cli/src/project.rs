//! Writes the files of a new app.
//!
//! The files for the platforms are those of `examples/notes-native`, with other names.
//! That app is built and tried, so a new app gets files that work.

use std::{
    env, fs, io,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};

use crate::{framework, name::Names};

macro_rules! template {
    ($path:literal) => {
        include_str!(concat!("../template/", $path))
    };
}

macro_rules! sources {
    ($($path:literal),* $(,)?) => {
        &[$(($path, template!($path))),*]
    };
}

/// The app itself, and its tests.
const SOURCES: &[(&str, &str)] = sources![
    "assets/images/.gitkeep",
    "env/debug.json",
    "env/production.json",
    "env/profile.json",
    "src/app.rs",
    "src/core/api/client.rs",
    "src/core/api/error.rs",
    "src/core/api/mod.rs",
    "src/core/cache.rs",
    "src/core/constants/mod.rs",
    "src/core/constants/storage_keys.rs",
    "src/core/enums/language.rs",
    "src/core/enums/mod.rs",
    "src/core/env/flavor.rs",
    "src/core/env/mod.rs",
    "src/core/i18n/de.rs",
    "src/core/i18n/en.rs",
    "src/core/i18n/mod.rs",
    "src/core/logger.rs",
    "src/core/mod.rs",
    "src/core/security/mod.rs",
    "src/core/security/secure_storage.rs",
    "src/core/storage.rs",
    "src/core/theme/colors.rs",
    "src/core/theme/mod.rs",
    "src/core/ui/button.rs",
    "src/core/ui/mod.rs",
    "src/core/ui/text.rs",
    "src/core/utils/.gitkeep",
    "src/features/mod.rs",
    "src/features/notes/data.rs",
    "src/features/notes/domain.rs",
    "src/features/notes/mod.rs",
    "src/features/notes/screen.rs",
    "src/features/notes/state.rs",
    "src/features/settings/data.rs",
    "src/features/settings/mod.rs",
    "src/features/settings/screen.rs",
    "src/features/settings/state.rs",
    "src/lib.rs",
    "tests/api.rs",
    "tests/cache.rs",
    "tests/env.rs",
    "tests/notes.rs",
    "tests/security.rs",
    "tests/settings.rs",
    "tests/storage.rs",
];

macro_rules! notes {
    ($path:literal) => {
        include_str!(concat!("../../examples/notes-native/", $path))
    };
}

macro_rules! binaries {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_bytes!(concat!("../../examples/notes-native/", $path)))),*]
    };
}

const BINARIES: &[(&str, &[u8])] = binaries![
    "android/gradle/wrapper/gradle-wrapper.jar",
    "apple/App/Assets.xcassets/AppIcon.appiconset/AppIcon.png",
    "web/page/apple-touch-icon.png",
];

/// Create the app in `folder`, which must not exist or be empty. It gets a copy of Everyrust, or
/// uses the one in `own`.
pub fn create(folder: &Path, names: &Names, own: Option<&Path>) -> Result<()> {
    match fs::read_dir(folder) {
        Ok(mut files) => ensure!(
            files.next().is_none(),
            "{} is not empty. Choose a new folder",
            folder.display()
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => bail!("could not use {}: {error}", folder.display()),
    }
    fs::create_dir_all(folder).with_context(|| format!("could not create {}", folder.display()))?;

    let everyrust = if let Some(path) = own {
        let everyrust = path
            .canonicalize()
            .ok()
            .filter(|path| path.join("everyrust_ui/Cargo.toml").exists())
            .with_context(|| format!("there is no Everyrust in {}", path.display()))?;
        relative(&folder.canonicalize()?, &everyrust)?
    } else {
        framework::install(folder)?;
        framework::FOLDER.into()
    };

    for (path, text) in files(names, &everyrust) {
        write(&folder.join(path), text.as_bytes())?;
    }
    for (path, content) in BINARIES {
        write(&folder.join(path), content)?;
    }
    make_executable(&folder.join("android/gradlew"))?;
    if let Some(sdk) = android_sdk() {
        // Gradle finds the SDK here. The file is not for other computers, so Git ignores it.
        let path = sdk.replace('\\', "\\\\").replace(':', "\\:");
        write(
            &folder.join("android/local.properties"),
            format!("sdk.dir={path}\n").as_bytes(),
        )?;
    }
    Ok(())
}

/// The text files of the app, with their paths. `everyrust` is the way from the app's
/// folder to Everyrust.
#[allow(clippy::too_many_lines)] // It is a list.
fn files(names: &Names, everyrust: &str) -> Vec<(String, String)> {
    let Names {
        display,
        library,
        project,
        id,
    } = names;
    let fill = |text: &str| {
        text.replace("{{display}}", display)
            .replace("{{crate}}", library)
            .replace("{{type}}", project)
            .replace("{{id}}", id)
            .replace("{{everyrust}}", everyrust)
    };
    // From the folders `apple` and `android`.
    let repository = &format!("../{everyrust}");
    let activity = format!(
        "android/app/src/main/kotlin/{}/MainActivity.kt",
        id.replace('.', "/")
    );
    let library_name = ("notes_native", library.as_str());
    let android_id = ("com.everyrust.examples.notes", id.as_str());

    let files: Vec<(&str, String)> = vec![
        ("Cargo.toml", fill(template!("workspace.toml"))),
        ("rust-toolchain.toml", template!("toolchain.toml").into()),
        (".gitignore", template!("gitignore").into()),
        (".gitattributes", template!("gitattributes").into()),
        ("README.md", fill(template!("README.md"))),
        ("web/Cargo.toml", fill(template!("web.toml"))),
        (
            "web/src/main.rs",
            rename(notes!("web/src/main.rs"), &[library_name]),
        ),
        (
            "web/page/index.html",
            rename(
                notes!("web/page/index.html"),
                &[library_name, (">Notes<", &format!(">{display}<"))],
            ),
        ),
        (
            "apple/project.yml",
            rename(
                notes!("apple/project.yml"),
                &[
                    library_name,
                    ("com.everyrust.examples.NotesApp", id),
                    ("NotesApp", project),
                    ("\"Notes\"", &format!("\"{display}\"")),
                    ("../../..", repository),
                ],
            ),
        ),
        (
            "apple/build-rust.sh",
            rename(
                notes!("apple/build-rust.sh"),
                &[library_name, ("/../shared/", "/../")],
            ),
        ),
        ("apple/debug-info.sh", notes!("apple/debug-info.sh").into()),
        (
            "apple/App/AppMain.swift",
            notes!("apple/App/AppMain.swift").into(),
        ),
        (
            "apple/App/Info.plist",
            notes!("apple/App/Info.plist").into(),
        ),
        (
            "apple/App/Assets.xcassets/Contents.json",
            notes!("apple/App/Assets.xcassets/Contents.json").into(),
        ),
        (
            "apple/App/Assets.xcassets/AppIcon.appiconset/Contents.json",
            notes!("apple/App/Assets.xcassets/AppIcon.appiconset/Contents.json").into(),
        ),
        ("web/page/icon.svg", notes!("web/page/icon.svg").into()),
        (
            "android/app/src/main/res/drawable/ic_launcher_foreground.xml",
            notes!("android/app/src/main/res/drawable/ic_launcher_foreground.xml").into(),
        ),
        (
            "android/app/src/main/res/drawable/ic_launcher_monochrome.xml",
            notes!("android/app/src/main/res/drawable/ic_launcher_monochrome.xml").into(),
        ),
        (
            "android/app/src/main/res/mipmap-anydpi/ic_launcher.xml",
            notes!("android/app/src/main/res/mipmap-anydpi/ic_launcher.xml").into(),
        ),
        (
            "android/settings.gradle.kts",
            rename(
                notes!("android/settings.gradle.kts"),
                &[("NotesNative", project), ("../../..", repository)],
            ),
        ),
        (
            "android/build.gradle.kts",
            notes!("android/build.gradle.kts").into(),
        ),
        (
            "android/gradle.properties",
            notes!("android/gradle.properties").into(),
        ),
        ("android/gradlew", notes!("android/gradlew").into()),
        ("android/gradlew.bat", notes!("android/gradlew.bat").into()),
        (
            "android/gradle/wrapper/gradle-wrapper.properties",
            notes!("android/gradle/wrapper/gradle-wrapper.properties").into(),
        ),
        (
            "android/app/build.gradle.kts",
            rename(
                notes!("android/app/build.gradle.kts"),
                &[library_name, android_id, ("../../shared", "../..")],
            ),
        ),
        (
            "android/app/src/main/AndroidManifest.xml",
            rename(
                notes!("android/app/src/main/AndroidManifest.xml"),
                &[("\"Notes\"", &format!("\"{display}\""))],
            ),
        ),
        (
            &activity,
            rename(
                notes!("android/app/src/main/kotlin/com/everyrust/examples/notes/MainActivity.kt"),
                &[library_name, android_id],
            ),
        ),
    ];
    let sources = SOURCES.iter().map(|(path, text)| (*path, fill(text)));
    files
        .into_iter()
        .chain(sources)
        .map(|(path, text)| (path.to_owned(), text))
        .collect()
}

/// Replace the names of the notes app.
fn rename(text: &str, names: &[(&str, &str)]) -> String {
    names.iter().fold(text.to_owned(), |text, (old, new)| {
        // The files are part of this program, so the tests find this.
        assert!(text.contains(old), "the notes app has no {old:?} here");
        text.replace(old, new)
    })
}

/// The way from one folder to another. A relative path also works for other people who
/// have both folders in the same places.
fn relative(from: &Path, to: &Path) -> Result<String> {
    let mut from_rest = from.components().peekable();
    let mut to_rest = to.components().peekable();
    while from_rest.peek().is_some() && from_rest.peek() == to_rest.peek() {
        from_rest.next();
        to_rest.next();
    }
    let path: PathBuf = from_rest
        .map(|_| Component::ParentDir)
        .chain(to_rest)
        .collect();
    let path = path.to_str().context("the path to Everyrust is not text")?;
    ensure!(
        !path.is_empty(),
        "an app can't be in Everyrust's own folder"
    );
    ensure!(
        !path.contains(['"', '\\', '$', '\n']),
        "the path to Everyrust has a character that build files can't have: {path}"
    );
    Ok(path.to_owned())
}

/// Only needed if the environment doesn't say where it is.
fn android_sdk() -> Option<String> {
    if env::var_os("ANDROID_HOME").is_some() {
        return None;
    }
    let home = env::home_dir()?;
    ["Library/Android/sdk", "Android/Sdk"]
        .iter()
        .map(|folder| home.join(folder))
        .find(|sdk| sdk.is_dir())?
        .to_str()
        .map(Into::into)
}

pub fn write(path: &Path, content: &[u8]) -> Result<()> {
    let folder = path.parent().context("a file is in a folder")?;
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(path, content))
        .with_context(|| format!("could not write {}", path.display()))
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
const fn make_executable(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_file_keeps_a_name_of_the_notes_app() {
        let names = Names::new(Path::new("my-app"), Some("bt.shop.app")).unwrap();
        let files = files(&names, "../everyrust");
        for (path, text) in &files {
            assert!(!text.contains("{{"), "{path}");
            // These have an example with notes too, but it is not from that app.
            if path.starts_with("src/") || path.starts_with("tests/") || path == "README.md" {
                continue;
            }
            for old in ["notes", "Notes", "examples", "shared/"] {
                assert!(
                    !text.contains(old) && !path.contains(old),
                    "{old} in {path}"
                );
            }
        }
        let text = |path: &str| &files.iter().find(|file| file.0 == path).unwrap().1;
        assert!(text("Cargo.toml").contains("\"../everyrust/everyrust_ui\""));
        assert!(text("apple/project.yml").contains("path: ../../everyrust/swift/EveryrustUI"));
        assert!(
            text("android/settings.gradle.kts")
                .contains("\"../../everyrust/android/everyrust-ui\"")
        );
        assert!(
            text("android/app/src/main/kotlin/bt/shop/app/MainActivity.kt")
                .starts_with("package bt.shop.app\n")
        );
    }

    #[test]
    fn relative_paths() {
        let path = |from: &str, to: &str| relative(Path::new(from), Path::new(to)).ok();
        assert_eq!(path("/a/b/app", "/a/lib").as_deref(), Some("../../lib"));
        assert_eq!(path("/a/lib/x/app", "/a/lib").as_deref(), Some("../.."));
        assert_eq!(path("/a", "/a"), None);
        assert_eq!(path("/a", "/$b"), None);
    }
}
