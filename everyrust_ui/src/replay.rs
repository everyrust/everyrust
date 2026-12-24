//! Keeps what happened in an app, so that changed code can get to the same place.
//!
//! This is only for development. New code starts with an empty model, and then gets the same
//! events and answers again. The numbers of nodes and requests change with the code, so a node
//! is remembered by its place and label, and a request by what it asked for.

use everyrust_core::App;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::diff::{Mounted, NodeId, Tree};
use crate::effects::{EffectRequest, EffectResponse, EffectResult};
use crate::ffi::Reply;
use crate::node::Widget;
use crate::{Action, Host, Node, UiEffect, UiEvent};

/// One thing that happened to the app.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Entry {
    Event {
        /// The way from the root to the node.
        path: Vec<Step>,
        /// The key of the row, for an action on one row of a list.
        row: Option<String>,
        action: Action,
    },
    Answer {
        /// The request, as the renderer got it.
        effect: Value,
        result: EffectResult,
    },
}

/// Finds a child of a node again after the code changed.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Step {
    key: Option<String>,
    kind: String,
    label: Option<String>,
    /// The place among the siblings that have the same key, kind and label.
    same: usize,
    /// The place among the siblings of this kind that have no key, and their number.
    place: usize,
    of: usize,
}

/// What happened since the app started.
#[derive(Default)]
pub struct Recorder {
    entries: Vec<Entry>,
    /// The requests without an answer.
    waiting: Vec<(u64, Value)>,
}

impl Recorder {
    pub fn asked(&mut self, requests: &[EffectRequest]) {
        let requests = requests.iter();
        self.waiting
            .extend(requests.map(|request| (request.id, describe(request))));
    }

    /// The entry for an answer. It is an [`Entry`] only if the app takes the answer.
    pub fn answered(&mut self, response: &EffectResponse) -> Option<Entry> {
        let index = self.waiting.iter().position(|(id, _)| *id == response.id)?;
        Some(Entry::Answer {
            effect: self.waiting.remove(index).1,
            result: response.result.clone(),
        })
    }

    pub fn push(&mut self, entry: Entry) {
        self.entries.push(entry);
    }
}

fn describe(request: &EffectRequest) -> Value {
    let mut effect =
        serde_json::to_value(&request.effect).expect("an effect has only types that JSON supports");
    if let Value::Object(fields) = &mut effect {
        // New code can have more of them. The request must still find its answer, because
        // otherwise a statement that inserts something would do it once more.
        fields.remove("migrations");
    }
    effect
}

/// The entry for an event, before the app gets it.
pub fn entry<Event>(tree: &Tree<Event>, event: &UiEvent) -> Option<Entry> {
    let mut path = Vec::new();
    let node = find(tree.root()?, event.node, &mut path)?;
    path.reverse();
    let row = match event.action {
        Action::Delete { row } | Action::RowAction { row, .. } => Some(
            node.children
                .iter()
                .find(|child| child.id == row)?
                .key
                .clone()?,
        ),
        _ => None,
    };
    Some(Entry::Event {
        path,
        row,
        action: event.action.clone(),
    })
}

/// Collects the way to the node, from the last step to the first.
fn find<'a, Event>(
    from: &'a Mounted<Event>,
    id: NodeId,
    path: &mut Vec<Step>,
) -> Option<&'a Mounted<Event>> {
    if from.id == id {
        return Some(from);
    }
    from.children.iter().enumerate().find_map(|(index, child)| {
        let found = find(child, id, path)?;
        path.push(Step::to(&from.children, index));
        Some(found)
    })
}

/// The event for an entry, if its node is still there.
fn event<Event>(tree: &Tree<Event>, entry: Entry) -> Option<UiEvent> {
    let Entry::Event { path, row, action } = entry else {
        return None;
    };
    let node = path.iter().try_fold(tree.root()?, |node, step| {
        step.follow(&node.children)
            .map(|index| &node.children[index])
    })?;
    let row = || {
        let child = node.children.iter().find(|child| child.key == row)?;
        Some(child.id)
    };
    let action = match action {
        Action::Delete { .. } => Action::Delete { row: row()? },
        Action::RowAction { index, .. } => Action::RowAction { row: row()?, index },
        action => action,
    };
    Some(UiEvent {
        node: node.id,
        action,
    })
}

impl Step {
    fn to<Event>(siblings: &[Mounted<Event>], index: usize) -> Self {
        let child = &siblings[index];
        let (kind, label) = kind_and_label(&child.widget);
        let is_kind = |other: &&Mounted<Event>| {
            other.key.is_none() && kind_and_label(&other.widget).0 == kind
        };
        let is_same = |other: &&Mounted<Event>| {
            other.key == child.key && kind_and_label(&other.widget) == (kind.clone(), label.clone())
        };
        Self {
            same: siblings[..index].iter().filter(is_same).count(),
            place: siblings[..index].iter().filter(is_kind).count(),
            of: siblings.iter().filter(is_kind).count(),
            key: child.key.clone(),
            kind,
            label,
        }
    }

    fn follow<Event>(&self, siblings: &[Mounted<Event>]) -> Option<usize> {
        let kinds: Vec<_> = siblings
            .iter()
            .map(|child| (&child.key, kind_and_label(&child.widget)))
            .collect();
        let nth = |n: usize, is_it: &IsIt| {
            let mut matching = kinds.iter().enumerate();
            matching
                .by_ref()
                .filter(|(_, (key, (kind, label)))| is_it(key, kind, label))
                .nth(n)
                .map(|(index, _)| index)
        };
        if self.key.is_some() {
            // The label of a row can say anything, but its key says which one it is.
            return nth(0, &|key, kind, _| *key == self.key && kind == self.kind);
        }
        let same = nth(self.same, &|key, kind, label| {
            key.is_none() && kind == self.kind && *label == self.label
        });
        same.or_else(|| {
            // The label is another one now. The place says which it is, if there are as many as
            // before. Otherwise it could be a button that does something else.
            let is_kind = |key: &Option<String>, kind: &str, _: &Option<String>| {
                key.is_none() && kind == self.kind
            };
            let count = kinds
                .iter()
                .filter(|(key, (kind, label))| is_kind(key, kind, label));
            (count.count() == self.of).then(|| nth(self.place, &is_kind))?
        })
    }
}

/// Whether a node with this key, kind and label is the one.
type IsIt<'a> = dyn Fn(&Option<String>, &str, &Option<String>) -> bool + 'a;

/// Such as `button` and `Save`.
fn kind_and_label(widget: &Widget) -> (String, Option<String>) {
    if let Widget::Image { label, .. } = widget {
        // It can contain a whole file.
        return ("image".into(), Some(label.clone()));
    }
    let mut widget = serde_json::to_value(widget).expect("a widget is JSON for the renderer");
    let mut take = |name| match widget.get_mut(name).map(Value::take) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    };
    let kind = take("type").unwrap_or_default();
    if kind == "plugin" {
        return (kind, take("name"));
    }
    (kind, take("label").or_else(|| take("title")))
}

/// For development: answers what a server that swaps the code asks.
impl<A> Host<A>
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect>,
{
    /// Handle one request of the development server. The first byte says which:
    ///
    /// - `s`: [`start`](Self::start)
    /// - `d` and an event: [`dispatch`](Self::dispatch)
    /// - `r` and an answer: [`resolve`](Self::resolve)
    /// - `p` and a history: get to the same place in changed code
    ///
    /// The answer is the length of the reply in 4 bytes, the reply, and what has to be added to
    /// the history, all in JSON.
    ///
    /// # Panics
    ///
    /// If the app panics.
    pub fn develop(&mut self, request: &[u8]) -> Vec<u8> {
        self.recorder.get_or_insert_default();
        let (kind, content) = request.split_first().unwrap_or((&0, &[]));
        let reply = match kind {
            b's' => self.start(),
            b'd' => self.dispatch(content),
            b'r' => self.resolve(content),
            b'p' => match serde_json::from_slice(content) {
                Ok(history) => self.replay(history).to_json(),
                Err(error) => {
                    Reply::error(format!("the history is not readable: {error}")).to_json()
                }
            },
            _ => Reply::error("the development server is of another version".into()).to_json(),
        };
        let length = u32::try_from(reply.len()).expect("a reply has less than 4 GB");
        let mut answer = length.to_be_bytes().to_vec();
        answer.extend(reply);
        answer.extend(self.take_history());
        answer
    }

    /// What happened since the last call, as JSON.
    pub(crate) fn take_history(&mut self) -> Vec<u8> {
        let entries = self.recorder.get_or_insert_default();
        serde_json::to_vec(&std::mem::take(&mut entries.entries))
            .expect("the history has only types that JSON supports")
    }

    /// Start the app, and let everything in `history` happen again. Requests that have an answer
    /// in it are not made again. The others are in the reply.
    pub(crate) fn replay(&mut self, history: Vec<Entry>) -> Reply {
        self.recorder.get_or_insert_default();
        #[cfg(not(target_arch = "wasm32"))]
        self.outstanding.skip_used_ids();
        let Reply {
            mut effects, theme, ..
        } = self.begin();
        let mut lost = 0;
        for entry in history {
            let reply = if let Entry::Answer { effect, result } = entry {
                let request = effects
                    .iter()
                    .position(|request| describe(request) == effect);
                request.map(|index| {
                    let id = effects.remove(index).id;
                    self.respond(EffectResponse { id, result })
                })
            } else {
                event(self.tree(), entry).map(|event| self.handle(event))
            };
            match reply {
                Some(reply) if reply.error.is_none() => effects.extend(reply.effects),
                _ => lost += 1,
            }
        }
        Reply {
            patches: self.tree().whole().into_iter().collect(),
            effects,
            theme,
            error: (lost > 0).then(|| {
                format!("the code changed, so {lost} earlier events have no place in it any more")
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use everyrust_core::{Command, render::render};

    use super::*;
    use crate::{Button, Column, Http, List, Patch, Text, TextField, WireNode};

    /// Two versions of an app: with `NEW`, the code has changed.
    #[derive(Default)]
    struct Notes<const NEW: bool>;

    #[derive(Default)]
    struct Model {
        text: String,
        notes: Vec<String>,
        loaded: u8,
    }

    #[derive(Clone)]
    enum Event {
        Load,
        Loaded(#[allow(dead_code)] everyrust_http::Result<everyrust_http::Response<Vec<u8>>>),
        Typed(String),
        Add,
        Clear,
        Delete(String),
    }

    impl<const NEW: bool> App for Notes<NEW> {
        type Event = Event;
        type Model = Model;
        type ViewModel = Node<Event>;
        type Effect = UiEffect;

        fn update(&self, event: Event, model: &mut Model) -> Command<UiEffect, Event> {
            match event {
                Event::Load => {
                    let get = |url| Http::get(url).build().then_send(Event::Loaded);
                    let old = get("https://example.com/a");
                    return if NEW {
                        old.and(get("https://example.com/new"))
                    } else {
                        old
                    };
                }
                Event::Loaded(_) => model.loaded += 1,
                Event::Typed(text) => model.text = text,
                Event::Add => model.notes.push(std::mem::take(&mut model.text)),
                Event::Clear => model.notes.clear(),
                Event::Delete(note) => model.notes.retain(|n| *n != note),
            }
            render()
        }

        fn view(&self, model: &Model) -> Node<Event> {
            let mut content = Column::new();
            if NEW {
                content = content
                    .child(Text::new("New").title())
                    .child(Button::new("Clear", Event::Clear));
            }
            content
                .child(TextField::new(
                    if NEW { "Your note" } else { "Note" },
                    &model.text,
                    Event::Typed,
                ))
                .child(Button::new("Add", Event::Add))
                .child(
                    List::new(&model.notes, |note| (*note).clone(), Text::new)
                        .on_delete(Event::Delete),
                )
                .child(Text::new(format!("Loaded {}", model.loaded)))
                .into()
        }
    }

    fn host<const NEW: bool>() -> Host<Notes<NEW>> {
        Host::default().on_start(Event::Load)
    }

    fn develop<const NEW: bool>(host: &mut Host<Notes<NEW>>, request: &str) -> (Value, Vec<Entry>) {
        let answer = host.develop(request.as_bytes());
        let (length, rest) = answer.split_first_chunk().unwrap();
        let (reply, history) = rest.split_at(u32::from_be_bytes(*length) as usize);
        (
            serde_json::from_slice(reply).unwrap(),
            serde_json::from_slice(history).unwrap(),
        )
    }

    fn texts(node: &WireNode) -> Vec<String> {
        let own = match &node.widget {
            Widget::Text { value, .. } | Widget::TextField { value, .. } => Some(value.clone()),
            _ => None,
        };
        let children = node.children.iter().flat_map(texts);
        own.into_iter().chain(children).collect()
    }

    fn screen(reply: &Reply) -> Vec<String> {
        match &reply.patches[..] {
            [Patch::Root { node }] => texts(node),
            other => panic!("not the whole screen: {other:?}"),
        }
    }

    /// What a user did in the old version.
    fn history() -> Vec<Entry> {
        let mut old = host::<false>();
        let answer = r#"{"type":"response","status":200,"headers":[],"body":""}"#;
        [
            "s".to_string(),
            r#"d{"node":6,"action":{"type":"resize","width":400}}"#.into(),
            format!(r#"r{{"id":1,"result":{answer}}}"#),
            r#"d{"node":7,"action":{"type":"change","text":"Milk"}}"#.into(),
            r#"d{"node":8,"action":{"type":"press"}}"#.into(),
            r#"d{"node":7,"action":{"type":"change","text":"Eggs"}}"#.into(),
            r#"d{"node":8,"action":{"type":"press"}}"#.into(),
            r#"d{"node":9,"action":{"type":"delete","row":11}}"#.into(),
            r#"d{"node":7,"action":{"type":"change","text":"Bre"}}"#.into(),
            // No such node, so it didn't happen.
            r#"d{"node":99,"action":{"type":"press"}}"#.into(),
        ]
        .iter()
        .flat_map(|request| develop(&mut old, request).1)
        .collect()
    }

    #[test]
    fn the_same_code_gets_to_the_same_place() {
        let history = history();
        assert_eq!(history.len(), 8);
        let mut again = host::<false>();
        let reply = again.replay(history);
        assert_eq!(reply.error, None);
        assert_eq!(screen(&reply), ["Bre", "Eggs", "Loaded 1"]);
        assert!(reply.effects.is_empty(), "the request has its answer");
        // The history is whole again, for the next change.
        let history: Vec<Entry> = serde_json::from_slice(&again.take_history()).unwrap();
        assert_eq!(history.len(), 8);
    }

    #[test]
    fn changed_code_keeps_what_the_user_did() {
        let mut new = host::<true>();
        let reply = new.replay(history());
        assert_eq!(reply.error, None);
        // The field has another label, and there is a button in front of "Add" now.
        assert_eq!(screen(&reply), ["New", "Bre", "Eggs", "Loaded 1"]);
        // Only the request that is new.
        assert_eq!(reply.effects.len(), 1);
        assert_eq!(
            describe(&reply.effects[0])["url"],
            "https://example.com/new"
        );
    }

    #[test]
    fn what_has_no_place_any_more_is_left_out() {
        let mut history = history();
        if let Entry::Event { path, .. } = &mut history[3] {
            // It was the button "Send", and there was one more button.
            path[0].label = Some("Send".into());
            path[0].of = 2;
        }
        let reply = host::<false>().replay(history);
        assert_eq!(screen(&reply), ["Bre", "Eggs", "Loaded 1"]);
        // The press, and the delete of the row that it made.
        assert!(reply.error.unwrap().contains("2 earlier events"));
    }

    #[test]
    fn a_statement_finds_its_answer_after_a_new_migration() {
        let request = |migrations| EffectRequest {
            id: 1,
            effect: crate::effects::Effect::Database {
                name: "shop",
                migrations,
                statements: vec![everyrust_db::Statement::new("INSERT", Vec::new())],
            },
        };
        assert_eq!(
            describe(&request(&["CREATE a"])),
            describe(&request(&["CREATE a", "CREATE b"]))
        );
    }

    #[test]
    fn a_request_that_is_not_known_is_an_error() {
        let (reply, history) = develop(&mut host::<false>(), "?");
        assert!(reply["error"].is_string());
        assert!(history.is_empty());
    }
}
