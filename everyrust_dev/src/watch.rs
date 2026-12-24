use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

type Files = HashMap<PathBuf, (SystemTime, u64)>;

/// Waits until a file of the app changes.
///
/// It looks at all files a few times each second. An app has few enough for this, and it works
/// the same on every computer.
pub struct Watcher {
    folder: PathBuf,
    files: Files,
}

/// Results of a build, and the projects for Xcode and Gradle, which have no Rust code.
const IGNORED: [&str; 6] = [
    "target",
    "build",
    "node_modules",
    "apple",
    "android",
    "Cargo.lock",
];

const PAUSE: Duration = Duration::from_millis(200);

impl Watcher {
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.into(),
            files: files(folder),
        }
    }

    /// Return after the next change, or at once if there was one since the last call.
    pub fn wait(&mut self) {
        loop {
            let now = files(&self.folder);
            if now != self.files {
                self.files = now;
                self.settle();
                return;
            }
            thread::sleep(PAUSE);
        }
    }

    /// An editor or Git can write several files, one after the other.
    fn settle(&mut self) {
        loop {
            thread::sleep(Duration::from_millis(50));
            let now = files(&self.folder);
            if now == self.files {
                return;
            }
            self.files = now;
        }
    }
}

fn files(folder: &Path) -> Files {
    let mut files = Files::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || IGNORED.contains(&&*name) {
                continue;
            }
            let Ok(data) = entry.metadata() else { continue };
            if data.is_dir() {
                folders.push(entry.path());
            } else if let Ok(time) = data.modified() {
                files.insert(entry.path(), (time, data.len()));
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_files_count() {
        let folder = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("src/app.rs", "a");
        let mut watcher = Watcher::new(folder.path());
        for path in ["target/x", "apple/App.swift", ".git/HEAD", "Cargo.lock"] {
            write(path, "x");
        }
        assert_eq!(files(folder.path()), watcher.files);

        write("src/app.rs", "changed");
        watcher.wait();
        write("env/debug.json", "{}");
        watcher.wait();
        assert_eq!(watcher.files.len(), 2);
    }
}
