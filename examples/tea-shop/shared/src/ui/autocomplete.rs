use everyrust_ui::prelude::*;

use crate::Event;

/// How many options are shown at once.
const MOST: usize = 6;

/// A text field that suggests the options that fit what the user has typed.
///
/// `on_change` receives the new text, whether the user typed it or chose an option:
///
/// ```ignore
/// // In the model: town: String
/// // In the events: TownChanged(String)
/// // In `update`: Event::TownChanged(town) => model.town = town,
///
/// app_autocomplete("Town", &model.town, ["Paro", "Punakha"], Event::TownChanged)
/// ```
///
/// The user can also write something that is not an option. If your app can't use that, say
/// so with `.error(…)`, as for every text field.
pub fn app_autocomplete(
    label: impl Into<String>,
    text: &str,
    options: impl IntoIterator<Item = impl Into<String>>,
    on_change: impl Fn(String) -> Event + Clone + Send + Sync + 'static,
) -> TextField<Event> {
    let options = matches(text, options.into_iter().map(Into::into));
    let shown = options.clone();
    let on_choose = on_change.clone();
    TextField::new(label, text, on_change)
        .suggestions(shown, move |index| on_choose(options[index].clone()))
}

/// The options that contain the text, in any case. First those that begin with it, then
/// those with a word that begins with it.
fn matches(text: &str, options: impl Iterator<Item = String>) -> Vec<String> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, String)> = options
        .filter_map(|option| {
            let name = option.to_lowercase();
            let rank = if name == text {
                // There is nothing left to suggest.
                return None;
            } else if name.starts_with(&text) {
                0
            } else if name.split_whitespace().any(|word| word.starts_with(&text)) {
                1
            } else if name.contains(&text) {
                2
            } else {
                return None;
            };
            Some((rank, option))
        })
        .collect();
    // Keeps the order of the options that are equally good.
    found.sort_by_key(|(rank, _)| *rank);
    found.truncate(MOST);
    found.into_iter().map(|(_, option)| option).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str, options: &[&str]) -> Vec<String> {
        matches(text, options.iter().map(ToString::to_string))
    }

    #[test]
    fn the_best_options_come_first() {
        let teas = ["Iced tea", "Steamed milk", "Green", "Tea", "Teapot", "ÉTÉ"];
        assert_eq!(
            find("te", &teas),
            ["Tea", "Teapot", "Iced tea", "Steamed milk"]
        );
        assert_eq!(find(" TEA ", &teas), ["Teapot", "Iced tea", "Steamed milk"]);
        assert_eq!(find("ét", &teas), ["ÉTÉ"]);
        assert!(find("", &teas).is_empty());
        assert!(find("x", &teas).is_empty());
        assert_eq!(find("a", &["ab"; 9]).len(), MOST);
    }
}
