//! The widgets that `everyrust add` copies into an app.

use std::{
    fmt::Write,
    fs::{self, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

pub struct Widget {
    name: &'static str,
    about: &'static str,
    /// What `ui/mod.rs` makes public.
    items: &'static str,
    code: &'static str,
}

const WIDGETS: [Widget; 3] = [
    Widget {
        name: "accordion",
        about: "Sections with a title that open and close",
        items: "app_accordion",
        code: include_str!("../kit/accordion.rs"),
    },
    Widget {
        name: "autocomplete",
        about: "A text field that suggests options from a list",
        items: "app_autocomplete",
        code: include_str!("../kit/autocomplete.rs"),
    },
    Widget {
        name: "bento",
        about: "Cards of different widths that fill every row",
        items: "{Tile, app_bento}",
        code: include_str!("../kit/bento.rs"),
    },
];

pub fn list() -> String {
    WIDGETS.iter().fold(String::new(), |mut text, widget| {
        let _ = writeln!(text, "  {:<13} {}", widget.name, widget.about);
        text
    })
}

/// Copies the widget into the app that `here` is in, and returns the new file.
pub fn add(name: &str, here: &Path) -> Result<PathBuf> {
    let Some(widget) = WIDGETS.iter().find(|widget| widget.name == name) else {
        bail!(
            "there is no widget {name:?}. These can be added:\n\n{}",
            list()
        );
    };
    let Some(ui) = here
        .ancestors()
        .map(|folder| folder.join("shared/src/ui"))
        .find(|ui| ui.join("mod.rs").is_file())
    else {
        bail!("run this in the folder of your app. It needs the file shared/src/ui/mod.rs");
    };
    let index = ui.join("mod.rs");
    let modules = fs::read_to_string(&index)
        .with_context(|| format!("could not read {}", index.display()))?;

    // `create_new` never replaces a file, because it can have the user's changes.
    let file = ui.join(format!("{name}.rs"));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .and_then(|mut new| new.write_all(widget.code.as_bytes()))
        .with_context(|| format!("could not create {}", file.display()))?;
    fs::write(&index, with_module(&modules, widget))
        .with_context(|| format!("could not change {}", index.display()))?;
    Ok(file)
}

fn with_module(modules: &str, widget: &Widget) -> String {
    let mut lines: Vec<String> = modules.lines().map(Into::into).collect();
    let name = widget.name;
    insert(&mut lines, "mod ", format!("mod {name};"));
    let line = format!("pub use {name}::{};", widget.items);
    insert(&mut lines, "pub use ", line);
    lines.join("\n") + "\n"
}

/// Puts the line in its place between those that start in the same way, or at the end.
fn insert(lines: &mut Vec<String>, start: &str, line: String) {
    if lines.contains(&line) {
        return;
    }
    let similar = |other: &String| other.starts_with(start);
    let place = lines
        .iter()
        .position(|other| similar(other) && *other > line)
        .or_else(|| lines.iter().rposition(similar).map(|last| last + 1))
        .unwrap_or(lines.len());
    lines.insert(place, line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_stay_in_order() {
        let [accordion, _, bento] = &WIDGETS;
        let before =
            "//! Mine.\n\nmod button;\nmod text;\n\npub use button::{a, b};\npub use text::c;\n";
        let after = "//! Mine.\n\nmod accordion;\nmod bento;\nmod button;\nmod text;\n\n\
            pub use accordion::app_accordion;\npub use bento::{Tile, app_bento};\n\
            pub use button::{a, b};\npub use text::c;\n";
        let added = with_module(&with_module(before, bento), accordion);
        assert_eq!(added, after);
        assert_eq!(with_module(&added, bento), after);
        assert_eq!(
            with_module("", accordion),
            "mod accordion;\npub use accordion::app_accordion;\n"
        );
    }
}
