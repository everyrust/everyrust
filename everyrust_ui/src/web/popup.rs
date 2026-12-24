//! Lists that float below a field: the suggestions of a text field, and the options of a
//! menu for several choices. Whether they are open is known only to the page.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, ScrollIntoViewOptions, ScrollLogicalPosition};

use super::{dom::focus, window};

const OPEN: &str = "data-open";
const OPEN_MENU: &str = "details.er-menu[open]";

/// The input and the list of the text field that `element` is a part of.
fn suggestions(element: &Element) -> Option<(Element, Element)> {
    let field = element.closest(".er-field").ok()??;
    let input = field.query_selector("[role=combobox]").ok()??;
    let list = field.query_selector(".er-suggestions").ok()??;
    Some((input, list))
}

fn options(list: &Element) -> Vec<Element> {
    let options = list.children();
    (0..options.length())
        .filter_map(|i| options.item(i))
        .collect()
}

/// Open or close the suggestions of a text field, if it has any.
pub fn open(element: &Element, is_open: bool) {
    if let Some((input, list)) = suggestions(element) {
        let _ = list.toggle_attribute_with_force(OPEN, is_open);
        update(&input, &list);
        if is_open {
            show(&list);
        }
    }
}

/// Say on the input whether the list can be seen. Call it after either has changed.
pub fn update(input: &Element, list: &Element) {
    let is_visible = list.has_attribute(OPEN) && list.child_element_count() > 0;
    let _ = input.set_attribute("aria-expanded", if is_visible { "true" } else { "false" });
    if !is_visible {
        activate(input, list, None);
    }
}

/// Mark the option that the Enter key chooses. The focus stays in the input.
fn activate(input: &Element, list: &Element, active: Option<&Element>) {
    for option in options(list) {
        let is_active = active == Some(&option);
        let _ = option.set_attribute("aria-selected", if is_active { "true" } else { "false" });
    }
    if let Some(option) = active {
        let _ = input.set_attribute("aria-activedescendant", &option.id());
        show(option);
    } else {
        let _ = input.remove_attribute("aria-activedescendant");
    }
}

/// Scroll only as far as is needed.
fn show(element: &Element) {
    let scroll = ScrollIntoViewOptions::new();
    scroll.set_block(ScrollLogicalPosition::Nearest);
    element.scroll_into_view_with_scroll_into_view_options(&scroll);
}

/// Show all of a menu that was opened at the bottom of the page.
pub fn toggled(menu: &Element) {
    if let Ok(Some(options)) = menu.query_selector(":scope[open] > .er-options") {
        show(&options);
    }
}

/// Close what is open, except what `target` is a part of.
pub fn close_others(target: Option<&Element>) {
    let Some(document) = window().document() else {
        return;
    };
    let Ok(all) = document.query_selector_all(&format!(".er-suggestions[{OPEN}], {OPEN_MENU}"))
    else {
        return;
    };
    for index in 0..all.length() {
        let Some(popup) = all
            .item(index)
            .and_then(|node| node.dyn_into::<Element>().ok())
        else {
            continue;
        };
        let owner = popup.closest(".er-field").ok().flatten();
        if owner.is_some_and(|owner| owner.contains(target.map(AsRef::as_ref))) {
            continue;
        }
        if popup.tag_name() == "DETAILS" {
            let _ = popup.remove_attribute("open");
        } else {
            open(&popup, false);
        }
    }
}

/// Returns the suggestion that the user chose with the keyboard.
pub fn key(event: &KeyboardEvent, target: &Element) -> Option<Element> {
    // Those who write with an input method use the same keys for it.
    if event.is_composing() {
        return None;
    }
    let key = event.key();
    if key == "Escape" {
        if let Some(menu) = target.closest(OPEN_MENU).ok().flatten() {
            // And not the sheet that it is in.
            event.prevent_default();
            let _ = menu.remove_attribute("open");
            focus(menu.first_element_child().as_ref());
            return None;
        }
    }
    let (input, list) = suggestions(target).filter(|(input, _)| input == target)?;
    let options = options(&list);
    let is_visible = list.has_attribute(OPEN) && !options.is_empty();
    let active = options
        .iter()
        .position(|option| option.get_attribute("aria-selected").as_deref() == Some("true"));
    match key.as_str() {
        "ArrowDown" | "ArrowUp" if !options.is_empty() => {
            event.prevent_default();
            if !is_visible {
                open(&input, true);
            }
            let last = options.len() - 1;
            let next = match (key.as_str(), active) {
                ("ArrowDown", Some(index)) if index < last => index + 1,
                ("ArrowDown", _) => 0,
                (_, None | Some(0)) => last,
                (_, Some(index)) => index - 1,
            };
            activate(&input, &list, options.get(next));
            None
        }
        "Enter" if is_visible => {
            let option = options.into_iter().nth(active?)?;
            event.prevent_default();
            Some(option)
        }
        "Escape" if is_visible => {
            event.prevent_default();
            open(&input, false);
            None
        }
        _ => None,
    }
}

/// Whether a press here must not take the focus from the text field.
pub fn keeps_focus(target: &Element) -> bool {
    matches!(target.closest(".er-suggestions"), Ok(Some(_)))
}

/// What a click on `target` means: a suggestion, or a text field that shows its own.
pub fn clicked(target: &Element) -> Option<Element> {
    if let Ok(Some(option)) = target.closest(".er-suggestions > [role=option]") {
        return Some(option);
    }
    if target.dyn_ref::<HtmlElement>().is_some()
        && target.get_attribute("role").as_deref() == Some("combobox")
    {
        open(target, true);
    }
    None
}
