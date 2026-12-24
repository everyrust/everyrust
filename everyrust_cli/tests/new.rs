//! Runs the command, and builds the app that it makes.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn new(folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_everyrust"))
        .arg("new")
        .arg(folder)
        .output()
        .unwrap()
}

#[test]
fn a_new_app_passes_its_tests_and_is_not_overwritten() {
    let temporary = tempfile::tempdir().unwrap();
    let app = temporary.path().join("my-app");
    let output = new(&app);
    assert!(output.status.success(), "{output:?}");

    let output = Command::new(env!("CARGO"))
        .args(["test", "--package", "my_app"])
        .current_dir(&app)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("1 passed"), "{output:?}");

    let code = app.join("shared/src/lib.rs");
    fs::write(&code, "my work").unwrap();
    let output = new(&app);
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&code).unwrap(), "my work");
}
