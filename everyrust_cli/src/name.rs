use std::path::Path;

use anyhow::{Context, Result, ensure};

/// The names of an app, in the form that each platform wants.
#[derive(Debug, PartialEq, Eq)]
pub struct Names {
    /// For people: `My App`.
    pub display: String,
    /// The Rust library: `my_app`.
    pub library: String,
    /// The Xcode project: `MyApp`.
    pub project: String,
    /// The app stores: `com.example.myapp`.
    pub id: String,
}

/// Words that can't be the name of a Rust package here: keywords, crates that are part
/// of Rust, and crates that the app uses.
const NOT_FOR_RUST: &[&str] = &[
    "abstract",
    "alloc",
    "android_logger",
    "anyhow",
    "as",
    "async",
    "await",
    "become",
    "box",
    "break",
    "console_log",
    "const",
    "continue",
    "core",
    "crate",
    "do",
    "dyn",
    "else",
    "enum",
    "extern",
    "false",
    "final",
    "fn",
    "for",
    "gen",
    "if",
    "impl",
    "in",
    "let",
    "log",
    "loop",
    "macro",
    "match",
    "mod",
    "move",
    "mut",
    "override",
    "priv",
    "proc_macro",
    "pub",
    "ref",
    "return",
    "self",
    "serde",
    "serde_json",
    "static",
    "std",
    "struct",
    "super",
    "test",
    "trait",
    "true",
    "try",
    "type",
    "typeof",
    "unsafe",
    "unsized",
    "use",
    "virtual",
    "where",
    "while",
    "yield",
];

/// Words that can't be a part of a package name in Java or Kotlin.
const NOT_FOR_ANDROID: &[&str] = &[
    "abstract",
    "as",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "fun",
    "goto",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "int",
    "interface",
    "is",
    "long",
    "native",
    "new",
    "null",
    "object",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "void",
    "volatile",
    "when",
    "while",
];

impl Names {
    /// The name of the app is the name of its folder.
    pub fn new(folder: &Path, id: Option<&str>) -> Result<Self> {
        let name = folder
            .file_name()
            .and_then(|name| name.to_str())
            .context("the folder has no name")?;
        let words: Vec<&str> = name.split('-').collect();
        ensure!(
            name.starts_with(|c: char| c.is_ascii_lowercase())
                && words.iter().all(|word| is_word(word)),
            "{name:?} can't be the name of an app: use small letters a-z, digits and single \
             hyphens, and start with a letter, such as my-app"
        );
        let library = words.join("_");
        ensure!(
            !NOT_FOR_RUST.contains(&library.as_str()) && !library.starts_with("everyrust"),
            "{name:?} can't be the name of an app, because Rust or Everyrust uses it"
        );

        let id = id.map_or_else(|| format!("com.example.{}", words.concat()), Into::into);
        let parts: Vec<&str> = id.split('.').collect();
        ensure!(
            parts.len() >= 2
                && parts.iter().all(|part| {
                    is_word(part)
                        && part.starts_with(|c: char| c.is_ascii_lowercase())
                        && !NOT_FOR_ANDROID.contains(part)
                }),
            "{id:?} can't be the id of an app: use at least two parts with small letters a-z \
             and digits, such as --id bt.example.myapp, and no words that Java or Kotlin uses"
        );

        let capitals: Vec<String> = words.iter().map(|word| capitalised(word)).collect();
        Ok(Self {
            display: capitals.join(" "),
            library,
            project: capitals.concat(),
            id,
        })
    }
}

fn is_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn capitalised(word: &str) -> String {
    let (first, rest) = word.split_at(1);
    first.to_ascii_uppercase() + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &str, id: Option<&str>) -> Result<Names> {
        Names::new(Path::new(folder), id)
    }

    #[test]
    fn each_platform_gets_its_form() {
        let expected = Names {
            display: "My App 2".into(),
            library: "my_app_2".into(),
            project: "MyApp2".into(),
            id: "com.example.myapp2".into(),
        };
        assert_eq!(names("../apps/my-app-2", None).unwrap(), expected);
        let own = names("my-app", Some("bt.shop.app")).unwrap();
        assert_eq!(own.id, "bt.shop.app");
    }

    #[test]
    fn names_that_would_not_build_are_refused() {
        for name in [
            "My-app",
            "my_app",
            "my--app",
            "-app",
            "app-",
            "2app",
            "my app",
            "ཀ",
            "test",
            "match",
            "everyrust-ui",
            "..",
            "/",
        ] {
            assert!(names(name, Some("com.example.app")).is_err(), "{name}");
        }
        for id in [
            "app",
            "com..app",
            "com.new.app",
            "com.my-app",
            "Com.app",
            "com.2app",
        ] {
            assert!(names("app", Some(id)).is_err(), "{id}");
        }
        // The name is fine, but not as a part of the id.
        assert!(names("new", None).is_err());
        assert!(names("new", Some("com.example.app")).is_ok());
    }
}
