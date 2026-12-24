//! Runs the command, and builds the app that it makes.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

/// The tests of the widgets in `kit`. They are not copied with a widget, so they run here.
const WIDGET_TESTS: &str = r#"
#[cfg(test)]
mod widgets {
    use crate::core::ui::{Tile, app_autocomplete, app_bento};
    use everyrust_ui::{Widget, prelude::*};

    fn spans(width: Width, tiles: &str) -> Vec<u8> {
        let tiles = tiles.chars().map(|size| {
            let card = Card::new(Text::new("Tile"));
            if size == 'w' { Tile::Wide(card) } else { Tile::Small(card) }
        });
        let grid = Node::from(app_bento::<()>(width, tiles));
        let columns = |cell: &Node<()>| match cell.widget() {
            Widget::Cell { columns } => *columns,
            other => panic!("not a cell: {other:?}"),
        };
        grid.children().iter().map(columns).collect()
    }

    #[test]
    fn every_row_is_full() {
        assert_eq!(spans(Width::Narrow, "wss"), [2, 1, 1]);
        assert_eq!(spans(Width::Narrow, "sws"), [1, 1, 2]);
        assert_eq!(spans(Width::Narrow, "sw"), [2, 2]);
        assert_eq!(spans(Width::Wide, "wss"), [2, 1, 1]);
        assert_eq!(spans(Width::Wide, "sww"), [1, 3, 4]);
        assert!(spans(Width::Wide, "").is_empty());
    }

    fn find(text: &str, options: &[&str]) -> Vec<String> {
        let field = Node::from(app_autocomplete("Tea", text, options.iter().copied(), |_| ()));
        match field.widget() {
            Widget::TextField { suggestions, .. } => suggestions.clone().unwrap_or_default(),
            other => panic!("not a field: {other:?}"),
        }
    }

    #[test]
    fn the_best_options_come_first() {
        let teas = ["Iced tea", "Steamed milk", "Green", "Tea", "Teapot", "ÉTÉ"];
        assert_eq!(find("te", &teas), ["Tea", "Teapot", "Iced tea", "Steamed milk"]);
        assert_eq!(find(" TEA ", &teas), ["Teapot", "Iced tea", "Steamed milk"]);
        assert_eq!(find("ét", &teas), ["ÉTÉ"]);
        assert!(find("", &teas).is_empty());
        assert!(find("x", &teas).is_empty());
        assert_eq!(find("a", &["ab"; 9]).len(), 6);
    }
}
"#;

fn add(widget: &str, here: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_everyrust"))
        .args(["add", widget])
        .current_dir(here)
        .output()
        .unwrap()
}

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

    let ui = app.join("src/core/ui");
    for (widget, here) in [("autocomplete", &app), ("bento", &ui)] {
        let output = add(widget, here);
        assert!(output.status.success(), "{output:?}");
    }
    assert!(!add("nothing", &app).status.success());
    assert!(!add("bento", temporary.path()).status.success());
    let code = app.join("src/lib.rs");
    let uses = fs::read_to_string(&code).unwrap() + WIDGET_TESTS;
    fs::write(&code, uses).unwrap();

    let output = Command::new(env!("CARGO"))
        .args(["test", "--package", "my_app"])
        .current_dir(&app)
        .env_remove("CARGO_TARGET_DIR")
        // The app has no warnings, except that it doesn't use the new widgets yet.
        .env("RUSTFLAGS", "-Dwarnings -Adead_code -Aunused_imports")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    // Sixteen of the app, and two of the widgets.
    assert_eq!(text.matches("... ok").count(), 18, "{output:?}");

    let widget = ui.join("bento.rs");
    for file in [&code, &widget] {
        fs::write(file, "my work").unwrap();
    }
    assert!(!new(&app).status.success());
    assert!(!add("bento", &app).status.success());
    for file in [&code, &widget] {
        assert_eq!(fs::read_to_string(file).unwrap(), "my work");
    }
}
