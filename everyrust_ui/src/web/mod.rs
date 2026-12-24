//! Draws the UI as HTML, in Rust. `export_app!` calls [`run`] in a browser.

mod dates;
mod dom;
mod effects;
mod message;
mod popup;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use everyrust_core::App;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{
    CustomEvent, Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement,
    KeyboardEvent, PopStateEvent, Url, Window,
};

use crate::effects::{Effect, EffectRequest, EffectResponse, EffectResult};
use crate::ffi::Reply;
use crate::replay::Entry;
use crate::{Action, Host, Node, NodeId, UiEffect, UiEvent};
use dom::Dom;
use effects::Effects;
pub(crate) use effects::text_of;

/// The view of a plugin sends this, with JSON as the detail.
pub(crate) const PLUGIN_EVENT: &str = "everyrust-plugin";

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page, not in a worker")
}

/// Start the app and draw it in the page's body. `name` separates its storage
/// from that of other apps on the same origin. With `develop`, the page can load changed
/// code and be in the same place again.
pub fn run<A>(host: Host<A>, name: &str, develop: bool)
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect> + 'static,
{
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
        dom::show_failure();
    }));
    let runner = Rc::new(Runner {
        host: RefCell::new(host),
        dom: RefCell::new(Dom::new()),
        effects: Effects::new(name),
        message: RefCell::new(None),
        history: PageHistory::new(),
    });
    runner.listen();
    let mut is_again = false;
    let reply = if develop {
        runner.reload_when_asked();
        let history = take_saved_history();
        is_again = !history.is_empty();
        runner.host.borrow_mut().replay(history)
    } else {
        runner.host.borrow_mut().begin()
    };
    runner.receive(reply);
    // The browser draws nothing before this is done too.
    runner.resized();
    // A page can load in a tab that the user has not opened yet.
    runner.visibility_changed();
    runner.network_changed();
    // The history has the link too.
    if !is_again {
        runner.open_address();
    }
}

/// Where the history is while the page loads again. It is only for this tab.
const HISTORY: &str = "everyrust-history";

/// What happened before the page loaded changed code. It is used once, so that the user's own
/// reload starts the app from the beginning.
fn take_saved_history() -> Vec<Entry> {
    let Ok(Some(storage)) = window().session_storage() else {
        return Vec::new();
    };
    let history = storage.get_item(HISTORY).ok().flatten();
    let _ = storage.remove_item(HISTORY);
    let history = history.and_then(|history| serde_json::from_str(&history).ok());
    history.unwrap_or_default()
}

struct Runner<A: App> {
    host: RefCell<Host<A>>,
    dom: RefCell<Dom>,
    effects: Effects,
    /// The short message that the user sees now.
    message: RefCell<Option<message::Shown>>,
    history: PageHistory,
}

impl<A> Runner<A>
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect> + 'static,
{
    /// The development server's script sends this event, and then loads the page again.
    fn reload_when_asked(self: &Rc<Self>) {
        let runner = Rc::clone(self);
        listen("everyrust-reload", move |_| {
            let history = runner.host.borrow_mut().take_history();
            let history = String::from_utf8(history).unwrap_or_default();
            let storage = window().session_storage().ok().flatten();
            if storage.is_none_or(|storage| storage.set_item(HISTORY, &history).is_err()) {
                web_sys::console::warn_1(&"The app starts from the beginning".into());
            }
        });
    }

    /// Listen on the page instead of on each element, so that long lists stay cheap.
    fn listen(self: &Rc<Self>) {
        let runner = Rc::clone(self);
        listen("click", move |event| runner.clicked(&event));
        let runner = Rc::clone(self);
        listen("input", move |event| runner.typed(&event));
        let runner = Rc::clone(self);
        listen("change", move |event| {
            // The user leaves the field, so what is in it has to be a number.
            if let Some(field) = target(&event).filter(is_number) {
                runner.step_to(&field, number_in(&field));
            }
        });
        let runner = Rc::clone(self);
        listen("focusout", move |event| {
            // The same for a date or a time. A picker that belongs to the field has no focus
            // of its own.
            if let Some(field) = target(&event).filter(is_date_or_time) {
                runner.pick(&field, true);
            }
        });
        let runner = Rc::clone(self);
        listen("keydown", move |event| {
            // Filling in a form sends events with this name that have no key.
            if let (Some(event), Some(target)) = (event.dyn_ref::<KeyboardEvent>(), target(&event))
            {
                if let Some(option) = popup::key(event, &target) {
                    runner.choose(&option);
                }
            }
        });
        listen("mousedown", |event| {
            if target(&event).is_some_and(|target| popup::keeps_focus(&target)) {
                event.prevent_default();
            }
        });
        let runner = Rc::clone(self);
        listen("toggle", move |event| {
            if let Some(details) = target(&event) {
                popup::toggled(&details);
                runner.section_toggled(&details);
            }
        });
        for name in ["pointerdown", "focusin"] {
            listen(name, |event| popup::close_others(target(&event).as_ref()));
        }
        let runner = Rc::clone(self);
        listen("popstate", move |event| {
            runner.travelled(event.unchecked_ref());
        });
        let runner = Rc::clone(self);
        listen("resize", move |_| runner.resized());
        let runner = Rc::clone(self);
        listen("visibilitychange", move |_| runner.visibility_changed());
        for name in ["online", "offline"] {
            let runner = Rc::clone(self);
            listen(name, move |_| runner.network_changed());
        }
        let runner = Rc::clone(self);
        listen(PLUGIN_EVENT, move |event| {
            let output = event.dyn_ref::<CustomEvent>().map(CustomEvent::detail);
            let output = output.and_then(|output| output.as_string());
            let id = target(&event).as_ref().and_then(dom::owner);
            if let (Some(id), Some(output)) = (id, output) {
                runner.send(id, Action::Plugin { output });
            }
        });
        for name in ["cancel", "close"] {
            let runner = Rc::clone(self);
            listen(name, move |event| runner.closing(&event));
        }
    }

    /// The user closes a dialog in a way that the browser has, such as the Escape key.
    fn closing(self: &Rc<Self>, event: &Event) {
        let Some(dialog) = target(event).filter(|e| e.tag_name() == "DIALOG") else {
            return;
        };
        // The app decides. A browser can close it anyway, and then sends "close".
        event.prevent_default();
        let is_browsers = event.type_() == "close" && !self.dom.borrow().was_closed(&dialog);
        if event.type_() == "cancel" || is_browsers {
            self.close(&dialog);
        }
    }

    fn close(self: &Rc<Self>, dialog: &Element) {
        if let Some(id) = dom::id(dialog) {
            self.send(id, Action::Close);
        }
    }

    /// The user pressed the title of a section, or searched in the page for its text.
    fn section_toggled(self: &Rc<Self>, details: &Element) {
        let Some(id) = dom::id(details) else { return };
        let on = details.has_attribute("open");
        if self.dom.borrow_mut().toggle_section(id, on) {
            self.send(id, Action::Toggle { on });
        }
    }

    /// The user chose a suggestion.
    fn choose(self: &Rc<Self>, option: &Element) {
        let index = option.get_attribute("data-index");
        let (Some(id), Some(index)) = (
            dom::owner(option),
            index.and_then(|index| index.parse().ok()),
        ) else {
            return;
        };
        let input = option.closest(".er-field").ok().flatten();
        let input = input.and_then(|field| field.query_selector(".er-input").ok().flatten());
        popup::open(option, false);
        self.send(id, Action::Select { index });
        if let Some(input) = input {
            dom::go_to_end(&input);
        }
    }

    fn clicked(self: &Rc<Self>, event: &Event) {
        if let Some(option) = target(event).as_ref().and_then(popup::clicked) {
            self.choose(&option);
            return;
        }
        let Some(button) = target(event).and_then(|e| e.closest("button").ok().flatten()) else {
            return;
        };
        if dom::is_of_plugin(&button) {
            // It listens itself.
        } else if message::has(&button) {
            self.close_message(true);
        } else if button.matches(".er-back").is_ok_and(|yes| yes) {
            let screens = self.dom.borrow().screens_above_root();
            if let Some((navigation, depth @ 1..)) = screens {
                self.send(navigation, Action::Back { depth: depth - 1 });
            }
        } else if button.matches(".er-close").is_ok_and(|yes| yes) {
            if let Ok(Some(dialog)) = button.closest("dialog") {
                self.close(&dialog);
            }
        } else if button.matches(".er-clear").is_ok_and(|yes| yes) {
            self.clear(&button);
        } else if button.matches(".er-step").is_ok_and(|yes| yes) {
            let is_more = button.matches(".er-more").is_ok_and(|yes| yes);
            if let Some(id) = dom::owner(&button) {
                let value = self.dom.borrow().step(id, if is_more { 1 } else { -1 });
                self.step_to(&button, value);
            }
        } else if button.matches(".er-row-button").is_ok_and(|yes| yes) {
            self.row_button(&button);
        } else if let Some(index) = button
            .get_attribute("data-tab")
            .and_then(|i| i.parse().ok())
        {
            if let Some(tabs) = dom::owner(&button) {
                if self.dom.borrow_mut().select_tab(tabs, index) {
                    self.send(tabs, Action::Select { index });
                }
            }
        } else if button.matches(".er-card-press").is_ok_and(|yes| yes) {
            if let Some(id) = dom::owner(&button) {
                self.send(id, Action::Press);
            }
        } else if let Some(id) = dom::id(&button) {
            self.send(id, Action::Press);
        }
    }

    /// Change the number that `part` belongs to, if the new one is possible.
    fn step_to(self: &Rc<Self>, part: &Element, value: Option<i32>) {
        let Some(id) = dom::owner(part) else { return };
        let is_new = self.dom.borrow_mut().set_number(id, value);
        if let (true, Some(value)) = (is_new, value) {
            self.send(id, Action::Step { value });
        }
    }

    /// Take over the day or time in a field, if the user can choose it. When the user leaves
    /// the field and can't, it shows what it was.
    fn pick(self: &Rc<Self>, field: &Element, is_left: bool) {
        let (Some(id), Some(input)) = (dom::owner(field), field.dyn_ref::<HtmlInputElement>())
        else {
            return;
        };
        let action = self.dom.borrow_mut().pick(id, input, is_left);
        if let Some(action) = action {
            self.send(id, action);
        }
    }

    /// Empty the search bar that the button is in.
    fn clear(self: &Rc<Self>, button: &Element) {
        let input = button.previous_element_sibling();
        if let Some(input) = input.and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
            // Rust assumes that the bar shows this until it says otherwise.
            input.set_value("");
            dom::focus(Some(&input));
            if let Some(id) = dom::owner(&input) {
                let text = String::new();
                self.send(id, Action::Change { text });
            }
        }
    }

    fn row_button(self: &Rc<Self>, button: &Element) {
        let row = button.parent_element().expect("the button is in a row");
        let (Some(list), Some(id)) = (
            dom::owner(&row),
            row.first_element_child().as_ref().and_then(dom::id),
        ) else {
            return;
        };
        let neighbour = row
            .next_element_sibling()
            .or_else(|| row.previous_element_sibling());
        let action = button.get_attribute("data-action");
        let action = match action.and_then(|index| index.parse().ok()) {
            Some(index) => Action::RowAction { row: id, index },
            None => Action::Delete { row: id },
        };
        self.send(list, action);
        // Keep the place of someone who uses the keyboard.
        if !row.is_connected() {
            let same = match button.get_attribute("data-action") {
                Some(index) => format!("[data-action=\"{index}\"]"),
                None => ".er-delete".into(),
            };
            let next = neighbour.and_then(|row| row.query_selector(&same).ok().flatten());
            dom::focus(next.as_ref());
        }
    }

    fn typed(self: &Rc<Self>, event: &Event) {
        let Some(field) = target(event).filter(|field| !dom::is_of_plugin(field)) else {
            return;
        };
        if let Some(switch) = field
            .dyn_ref::<HtmlInputElement>()
            .filter(|input| input.type_() == "checkbox")
        {
            if let Some(id) = dom::owner(&field) {
                let index = field.get_attribute("data-index");
                if let Some(index) = index.and_then(|index| index.parse().ok()) {
                    self.dom.borrow_mut().toggle_option(id, index);
                    self.send(id, Action::Select { index });
                } else {
                    let on = switch.checked();
                    self.send(id, Action::Toggle { on });
                }
            }
            return;
        }
        if is_number(&field) {
            // While the user writes, the field can be empty or have half of a number.
            let value = number_in(&field);
            if dom::owner(&field).is_some_and(|id| self.dom.borrow().allows(id, value)) {
                self.step_to(&field, value);
            }
            return;
        }
        if is_date_or_time(&field) {
            self.pick(&field, false);
            return;
        }
        if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
            let index = usize::try_from(select.selected_index());
            if let (Some(id), Ok(index)) = (dom::owner(&field), index) {
                self.send(id, Action::Select { index });
            }
            return;
        }
        let text = if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
            input.value()
        } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
            area.value()
        } else {
            return;
        };
        if let Some(id) = dom::owner(&field) {
            self.send(id, Action::Change { text });
            popup::open(&field, true);
        }
    }

    /// The user pressed the browser's back or forward button, or we did it.
    fn travelled(self: &Rc<Self>, event: &PopStateEvent) {
        let by_user = self.history.arrived(&event.state());
        let screens = self.dom.borrow().screens_above_root();
        if let (true, Some((navigation, depth))) = (by_user, screens) {
            let wanted = self.history.depth.get();
            if wanted < depth {
                // Also updates the history, if the app stays where it is.
                self.send(navigation, Action::Back { depth: wanted });
                return;
            }
        }
        self.update_history();
        self.history.link.take();
    }

    fn resized(self: &Rc<Self>) {
        let width = window().inner_width().ok().and_then(|width| width.as_f64());
        let root = self.dom.borrow().root();
        if let (Some(width), Some(root)) = (width, root) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let width = width as u32;
            self.send(root, Action::Resize { width });
        }
    }

    fn visibility_changed(self: &Rc<Self>) {
        let is_hidden = window().document().is_some_and(|page| page.hidden());
        let root = self.dom.borrow().root();
        if let Some(root) = root {
            let foreground = !is_hidden;
            self.send(root, Action::Phase { foreground });
        }
    }

    fn network_changed(self: &Rc<Self>) {
        let online = window().navigator().on_line();
        let root = self.dom.borrow().root();
        if let Some(root) = root {
            self.send(root, Action::Online { online });
        }
    }

    /// Tell the app the address of the page, if it is more than the start of the app.
    fn open_address(self: &Rc<Self>) {
        let root = self.dom.borrow().root();
        let (Some(root), Ok(Some(address))) = (root, Address::of_page()) else {
            return;
        };
        let Address { page, start, link } = address;
        self.history.link.replace(Some((start, page)));
        self.send(root, Action::Link { url: link });
        // After a reload, the browser is still on its way to the start of the app.
        if !self.history.travelling.get() {
            self.history.link.take();
        }
    }

    fn send(self: &Rc<Self>, node: NodeId, action: Action) {
        let reply = self.host.borrow_mut().handle(UiEvent { node, action });
        self.receive(reply);
    }

    fn receive(self: &Rc<Self>, reply: Reply) {
        if let Some(error) = reply.error {
            // For example a click on a row that is being removed.
            web_sys::console::warn_1(&format!("The app rejected an event: {error}").into());
        }
        if let Some(theme) = &reply.theme {
            self.dom.borrow().set_theme(theme);
        }
        self.dom.borrow_mut().apply(reply.patches);
        self.update_history();
        for EffectRequest { id, effect } in reply.effects {
            if let Effect::Message { text, action } = effect {
                self.show_message(id, &text, action.as_deref());
                continue;
            }
            let runner = Rc::clone(self);
            let work = self.effects.begin(effect);
            wasm_bindgen_futures::spawn_local(async move {
                let result = runner.effects.finish(work).await;
                runner.respond(id, result);
            });
        }
    }

    fn respond(self: &Rc<Self>, id: u64, result: EffectResult) {
        let response = EffectResponse { id, result };
        let reply = self.host.borrow_mut().respond(response);
        self.receive(reply);
    }

    fn show_message(self: &Rc<Self>, id: u64, text: &str, action: Option<&str>) {
        self.close_message(false);
        let Some(message) = message::Shown::new(id, text, action) else {
            self.respond(id, EffectResult::Message { pressed: false });
            return;
        };
        let mut milliseconds = message.milliseconds;
        self.message.replace(Some(message));
        let runner = Rc::clone(self);
        wasm_bindgen_futures::spawn_local(async move {
            loop {
                message::wait(milliseconds).await;
                let is_in_use = match &*runner.message.borrow() {
                    Some(message) if message.id == id => message.is_in_use(),
                    _ => return,
                };
                if !is_in_use {
                    break;
                }
                milliseconds = 1_000;
            }
            runner.close_message(false);
        });
    }

    /// The time of the message is over, or the user pressed its button.
    fn close_message(self: &Rc<Self>, pressed: bool) {
        if let Some(message) = self.message.take() {
            message.remove();
            self.respond(message.id, EffectResult::Message { pressed });
        }
    }

    fn update_history(&self) {
        let depth = self.dom.borrow().screens_above_root();
        self.history.go_to(depth.map_or(0, |(_, depth)| depth));
    }
}

fn is_number(field: &Element) -> bool {
    field.matches(".er-number").is_ok_and(|yes| yes)
}

fn is_date_or_time(field: &Element) -> bool {
    field
        .matches("input:is([type=date], [type=time])")
        .is_ok_and(|yes| yes)
}

fn number_in(field: &Element) -> Option<i32> {
    let input = field.dyn_ref::<HtmlInputElement>()?;
    input.value().parse().ok()
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn listen(name: &str, handler: impl FnMut(Event) + 'static) {
    let closure = Closure::<dyn FnMut(Event)>::new(handler);
    window()
        // Before the page, because some events reach only their own element.
        .add_event_listener_with_callback_and_bool(name, closure.as_ref().unchecked_ref(), true)
        .expect("the window accepts listeners");
    // The app lives as long as the page.
    closure.forget();
}

/// The address of a page that was opened with a link.
struct Address {
    page: String,
    /// Where the app starts. It is not `/` if the app is in a folder of a website, which the
    /// page says with `<base href="/folder/">`.
    start: String,
    /// The address without that folder.
    link: String,
}

impl Address {
    fn of_page() -> Result<Option<Self>, JsValue> {
        let page = window().location().href()?;
        let url = Url::new(&page)?;
        let base = window().document().and_then(|page| page.base_uri().ok()?);
        let base = Url::new(&base.unwrap_or_default())?.pathname();
        let folder = &base[..=base.rfind('/').unwrap_or_default()];
        let path = url.pathname();
        let Some(path) = path.strip_prefix(folder) else {
            return Ok(None);
        };
        if matches!(path, "" | "index.html") && url.search().is_empty() {
            return Ok(None);
        }
        let link = format!("{}/{path}{}{}", url.origin(), url.search(), url.hash());
        let start = folder.to_owned();
        Ok(Some(Self { page, start, link }))
    }
}

/// Gives each screen above the root an entry in the browser's history, so that the
/// back button closes the screen and does not leave the app.
struct PageHistory {
    /// The number of screens above the root in the current entry.
    depth: Cell<usize>,
    /// We asked the browser to go back, and it has not done it yet.
    travelling: Cell<bool>,
    /// While the app opens a link: the address where the app starts, and that of the link.
    link: RefCell<Option<(String, String)>>,
}

impl PageHistory {
    fn new() -> Self {
        let state = Self::browser().state().unwrap_or_default();
        Self {
            // Not 0 if the page was reloaded on such a screen.
            depth: Cell::new(depth(&state)),
            travelling: Cell::new(false),
            link: RefCell::default(),
        }
    }

    fn browser() -> web_sys::History {
        window().history().expect("a page has a history")
    }

    fn go_to(&self, wanted: usize) {
        if self.travelling.get() {
            // Called again when we arrive.
            return;
        }
        let current = self.depth.get();
        if wanted < current {
            let delta = i32::try_from(current - wanted).unwrap_or(i32::MAX);
            self.travelling
                .set(Self::browser().go_with_delta(-delta).is_ok());
        }
        // The screen gets the address of the link, and what is below it the address of the app.
        let mut address = String::new();
        if wanted > current {
            if let Some((start, link)) = self.link.take() {
                let state = Self::browser().state().unwrap_or_default();
                let _ = Self::browser().replace_state_with_url(&state, "", Some(&start));
                address = link;
            }
        }
        for depth in current + 1..=wanted {
            #[allow(clippy::cast_precision_loss)]
            let state = JsValue::from_f64(depth as f64);
            // The browser refuses this if it happens too often. The app still works.
            let address = Some(address.as_str()).filter(|address| !address.is_empty());
            let browser = Self::browser();
            if browser.push_state_with_url(&state, "", address).is_ok() {
                self.depth.set(depth);
            }
        }
    }

    /// Returns whether the user did it.
    fn arrived(&self, state: &JsValue) -> bool {
        self.depth.set(depth(state));
        !self.travelling.replace(false)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn depth(state: &JsValue) -> usize {
    state.as_f64().map_or(0, |depth| depth as usize)
}
