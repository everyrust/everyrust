//! Runs the command, and builds the app that it makes.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

/// Uses all widgets, in a way that needs all of their code.
const USE_WIDGETS: &str = r#"
#[cfg(test)]
mod widgets {
    use super::{Event, ui::{Tile, app_accordion, app_autocomplete, app_bento}};
    use everyrust_ui::prelude::*;

    #[test]
    fn can_be_used() {
        let sections = [("One", Text::new("1")), ("Two", Text::new("2"))];
        let accordion = Node::from(app_accordion(sections, Some(1), |_| Event::AddPressed));
        let parts = |index: usize| accordion.children()[index].children().len();
        assert_eq!((parts(0), parts(1)), (1, 2));
        let field = Node::from(app_autocomplete("Tea", "g", ["Green", "Black"], |_| Event::AddPressed));
        assert!(matches!(
            field.widget(),
            everyrust_ui::Widget::TextField { suggestions: Some(teas), .. } if teas == &["Green"]
        ));
        let _ = app_bento(Width::Wide, [Tile::Small(Card::new(Text::new("1")))]);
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

    let ui = app.join("shared/src/ui");
    for (widget, here) in [("accordion", &app), ("autocomplete", &app), ("bento", &ui)] {
        let output = add(widget, here);
        assert!(output.status.success(), "{output:?}");
    }
    assert!(!add("nothing", &app).status.success());
    assert!(!add("bento", temporary.path()).status.success());
    let code = app.join("shared/src/lib.rs");
    let uses = fs::read_to_string(&code).unwrap() + USE_WIDGETS;
    fs::write(&code, uses).unwrap();

    let output = Command::new(env!("CARGO"))
        .args(["test", "--package", "my_app"])
        .current_dir(&app)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("4 passed"), "{output:?}");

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
