//! Commands that work on every computer, also without Xcode, Android or a device.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn everyrust(arguments: &[&str], here: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_everyrust"))
        .args(arguments)
        .current_dir(here)
        .output()
        .unwrap()
}

/// What the command says when it fails.
fn error(arguments: &[&str], here: &Path) -> String {
    let output = everyrust(arguments, here);
    assert!(!output.status.success(), "{arguments:?}: {output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn a_mistake_gets_an_answer_that_helps() {
    let temporary = tempfile::tempdir().unwrap();
    let outside = temporary.path();
    for command in [
        &["run"][..],
        &["build", "apk"],
        &["test"],
        &["analyze"],
        &["clean"],
        &["logs"],
    ] {
        let error = error(command, outside);
        assert!(error.contains("not the folder of an app"), "{error}");
    }
    assert!(everyrust(&["new", "my-app"], outside).status.success());
    let app = outside.join("my-app");
    assert!(error(&["build"], &app).contains("web, ios, ipa, apk or appbundle"));
    assert!(error(&["build", "windows"], &app).contains("can't build"));
    assert!(error(&["run", "--fast"], &app).contains("--fast"));
    assert!(error(&["run", "-d", "no such phone"], &app).contains("everyrust devices"));
    assert!(error(&["pub", "publish"], &app).contains("Use cargo"));
    // This one is from a clone, which Git updates.
    assert!(error(&["upgrade"], &app).contains("git pull"));
    assert!(error(&["fly"], &app).contains("everyrust run"));

    let output = everyrust(&["devices"], &app);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success() && text.contains("Browser"),
        "{text}"
    );
    assert!(everyrust(&["doctor"], &app).status.success());
}

#[test]
fn clean_deletes_only_what_builds_made() {
    let temporary = tempfile::tempdir().unwrap();
    assert!(
        everyrust(&["new", "my-app"], temporary.path())
            .status
            .success()
    );
    let app = temporary.path().join("my-app");
    let made = ["target/debug/x", "android/app/build/outputs/x"];
    let own = [
        "src/target.rs",
        "assets/build/x",
        "android/local.properties",
    ];
    for file in made.iter().chain(&own) {
        let file = app.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    // It works from a folder in the app too.
    let output = everyrust(&["clean"], &app.join("src"));
    assert!(output.status.success(), "{output:?}");
    assert!(made.iter().all(|file| !app.join(file).exists()));
    assert!(own.iter().all(|file| app.join(file).exists()));
    assert!(app.join("android/app/build.gradle.kts").exists());
    assert!(app.join(".everyrust/everyrust_ui/src/lib.rs").exists());
}
