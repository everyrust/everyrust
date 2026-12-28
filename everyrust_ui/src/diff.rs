//! Compares a new tree with the one on screen.

use std::collections::{HashMap, VecDeque};
use std::mem::{Discriminant, discriminant, take};

use serde::Serialize;

use crate::node::{Handler, Node, Widget};

/// Identifies a node on screen. Ids are never reused.
pub type NodeId = u64;

/// One change to the native UI. Apply patches in order.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Patch {
    /// Replace everything.
    Root { node: WireNode },
    /// Change what a node shows. Its children stay.
    Update {
        id: NodeId,
        widget: Widget,
        fill: bool,
    },
    /// Add a new node to `parent`, in front of the child `before`, or at the end.
    Insert {
        parent: NodeId,
        before: Option<NodeId>,
        node: WireNode,
    },
    /// Move a child of `parent` in front of the child `before`, or to the end.
    Move {
        parent: NodeId,
        id: NodeId,
        before: Option<NodeId>,
    },
    /// Remove a child of `parent`, and everything in it.
    Remove { parent: NodeId, id: NodeId },
}

/// A node and its children, as sent to the renderer.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct WireNode {
    pub id: NodeId,
    pub widget: Widget,
    /// Take all the free width.
    pub fill: bool,
    pub children: Vec<Self>,
}

/// A node that is on screen.
pub struct Mounted<Event> {
    pub id: NodeId,
    pub key: Option<String>,
    pub widget: Widget,
    pub fill: bool,
    pub handler: Option<Handler<Event>>,
    pub children: Vec<Self>,
}

impl<Event> Mounted<Event> {
    pub fn find_mut(&mut self, id: NodeId) -> Option<&mut Self> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    fn to_wire(&self) -> WireNode {
        WireNode {
            id: self.id,
            widget: self.widget.clone(),
            fill: self.fill,
            children: self.children.iter().map(Self::to_wire).collect(),
        }
    }
}

/// The tree that is on screen.
pub struct Tree<Event> {
    root: Option<Mounted<Event>>,
    next_id: NodeId,
}

impl<Event> Default for Tree<Event> {
    fn default() -> Self {
        Self {
            root: None,
            next_id: 1,
        }
    }
}

impl<Event> Tree<Event> {
    pub const fn root(&self) -> Option<&Mounted<Event>> {
        self.root.as_ref()
    }

    /// The current tree, for a renderer that has another one. The ids stay the same.
    pub fn whole(&self) -> Option<Patch> {
        let node = self.root.as_ref()?.to_wire();
        Some(Patch::Root { node })
    }

    pub fn find_mut(&mut self, id: NodeId) -> Option<&mut Mounted<Event>> {
        self.root.as_mut()?.find_mut(id)
    }

    /// Forget the current tree, so that the next one is sent whole.
    pub fn clear(&mut self) {
        self.root = None;
    }

    /// Make `new` the current tree, and return the changes.
    pub fn replace(&mut self, new: Node<Event>) -> Vec<Patch> {
        let mut patches = Vec::new();
        match self.root.take() {
            Some(mut root) if root.key == new.key && kind(&root.widget) == kind(&new.widget) => {
                self.update(&mut root, new, &mut patches);
                self.root = Some(root);
            }
            _ => {
                let root = self.mount(new);
                patches.push(Patch::Root {
                    node: root.to_wire(),
                });
                self.root = Some(root);
            }
        }
        patches
    }

    fn mount(&mut self, node: Node<Event>) -> Mounted<Event> {
        let id = self.next_id;
        self.next_id += 1;
        Mounted {
            id,
            key: node.key,
            widget: node.widget,
            fill: node.fill,
            handler: node.handler,
            children: node.children.into_iter().map(|c| self.mount(c)).collect(),
        }
    }

    fn update(&mut self, old: &mut Mounted<Event>, new: Node<Event>, patches: &mut Vec<Patch>) {
        if old.widget != new.widget || old.fill != new.fill {
            old.widget = new.widget;
            old.fill = new.fill;
            patches.push(Patch::Update {
                id: old.id,
                widget: old.widget.clone(),
                fill: old.fill,
            });
        }
        // Closures can't be compared, and the renderer never sees them.
        old.handler = new.handler;

        let parent = old.id;
        let matches = match_children(&old.children, &new.children);
        let mut slots: Vec<_> = take(&mut old.children).into_iter().map(Some).collect();

        let mut reused = vec![false; slots.len()];
        for index in matches.iter().flatten() {
            reused[*index] = true;
        }
        for (slot, reused) in slots.iter().zip(reused) {
            if let (Some(child), false) = (slot, reused) {
                patches.push(Patch::Remove {
                    parent,
                    id: child.id,
                });
            }
        }

        let in_place = longest_increasing(&matches);
        old.children = new
            .children
            .into_iter()
            .zip(&matches)
            .map(
                |(node, matched)| match matched.and_then(|index| slots[index].take()) {
                    Some(mut child) => {
                        self.update(&mut child, node, patches);
                        child
                    }
                    None => self.mount(node),
                },
            )
            .collect();

        // From last to first, so that the sibling after each child is already in
        // its final place.
        let mut before = None;
        for (index, child) in old.children.iter().enumerate().rev() {
            if matches[index].is_none() {
                patches.push(Patch::Insert {
                    parent,
                    before,
                    node: child.to_wire(),
                });
            } else if !in_place[index] {
                patches.push(Patch::Move {
                    parent,
                    id: child.id,
                    before,
                });
            }
            before = Some(child.id);
        }
    }
}

/// Only a widget of the same kind can take the place of another one. Each view of a plugin is a
/// kind of its own.
const fn kind(widget: &Widget) -> (Discriminant<Widget>, Option<&str>) {
    let name = match widget {
        Widget::Plugin { name, .. } => Some(name.as_str()),
        _ => None,
    };
    (discriminant(widget), name)
}

/// For each new child, the index of the old child it continues.
///
/// Children with a key match on the key. The others match in order, among
/// children with the same type of widget.
fn match_children<Event>(old: &[Mounted<Event>], new: &[Node<Event>]) -> Vec<Option<usize>> {
    let mut keyed = HashMap::new();
    let mut unkeyed: HashMap<_, VecDeque<usize>> = HashMap::new();
    for (index, child) in old.iter().enumerate() {
        let kind = kind(&child.widget);
        if let Some(key) = &child.key {
            keyed.entry((kind, key.as_str())).or_insert(index);
        } else {
            unkeyed.entry(kind).or_default().push_back(index);
        }
    }

    new.iter()
        .map(|node| {
            let kind = kind(&node.widget);
            node.key.as_ref().map_or_else(
                || unkeyed.get_mut(&kind).and_then(VecDeque::pop_front),
                |key| keyed.remove(&(kind, key.as_str())),
            )
        })
        .collect()
}

/// Marks a largest possible set of children that are already in the right
/// order, so that only the others have to move.
fn longest_increasing(matches: &[Option<usize>]) -> Vec<bool> {
    // `tails[n]` is the position that ends the best run of length `n + 1`.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = vec![None; matches.len()];
    for (position, value) in matches.iter().enumerate() {
        if value.is_none() {
            continue;
        }
        let length = tails.partition_point(|&tail| matches[tail] < *value);
        previous[position] = length.checked_sub(1).map(|n| tails[n]);
        if length == tails.len() {
            tails.push(position);
        } else {
            tails[length] = position;
        }
    }

    let mut marked = vec![false; matches.len()];
    let mut current = tails.last().copied();
    while let Some(position) = current {
        marked[position] = true;
        current = previous[position];
    }
    marked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animated, Button, Column, Row, Text, Transition, View};

    fn column(keys: &[u32]) -> Node<()> {
        Column::new()
            .children(
                keys.iter()
                    .map(|k| Text::new(k.to_string()).key(k.to_string())),
            )
            .into()
    }

    /// What a renderer does with the patches.
    fn apply(screen: &mut Option<WireNode>, patches: Vec<Patch>) {
        fn find(node: &mut WireNode, id: NodeId) -> Option<&mut WireNode> {
            if node.id == id {
                return Some(node);
            }
            node.children.iter_mut().find_map(|c| find(c, id))
        }
        fn place(parent: &mut WireNode, before: Option<NodeId>, node: WireNode) {
            let index = before.map_or(parent.children.len(), |id| {
                parent.children.iter().position(|c| c.id == id).unwrap()
            });
            parent.children.insert(index, node);
        }
        fn detach(parent: &mut WireNode, id: NodeId) -> WireNode {
            let index = parent.children.iter().position(|c| c.id == id).unwrap();
            parent.children.remove(index)
        }

        for patch in patches {
            if let Patch::Root { node } = patch {
                *screen = Some(node);
                continue;
            }
            let root = screen.as_mut().unwrap();
            match patch {
                Patch::Root { .. } => unreachable!(),
                Patch::Update { id, widget, fill } => {
                    let node = find(root, id).unwrap();
                    node.widget = widget;
                    node.fill = fill;
                }
                Patch::Insert {
                    parent,
                    before,
                    node,
                } => place(find(root, parent).unwrap(), before, node),
                Patch::Move { parent, id, before } => {
                    let parent = find(root, parent).unwrap();
                    let node = detach(parent, id);
                    place(parent, before, node);
                }
                Patch::Remove { parent, id } => {
                    detach(find(root, parent).unwrap(), id);
                }
            }
        }
    }

    #[test]
    fn an_equal_tree_needs_no_patches() {
        let mut tree = Tree::default();
        tree.replace(column(&[1, 2, 3]));
        assert_eq!(tree.replace(column(&[1, 2, 3])), []);
    }

    #[test]
    fn filling_is_an_update_and_reaches_the_containers() {
        let view = |fill: bool| -> Node<()> {
            let text = Text::new("a");
            let text = if fill { text.fill() } else { text.into() };
            let row = Row::new().child(text).child(Text::new("b"));
            Column::new().child(row).into()
        };
        let mut tree = Tree::default();
        tree.replace(view(false));
        let updates: Vec<_> = tree
            .replace(view(true))
            .into_iter()
            .map(|patch| match patch {
                Patch::Update { id, fill, .. } => (id, fill),
                other => panic!("{other:?}"),
            })
            .collect();
        // The column, the row and the first text.
        assert_eq!(updates, [(1, true), (2, true), (3, true)]);
    }

    #[test]
    fn moving_the_first_item_to_the_end_is_one_patch() {
        let mut tree = Tree::default();
        tree.replace(column(&[1, 2, 3, 4]));
        assert_eq!(
            tree.replace(column(&[2, 3, 4, 1])),
            [Patch::Move {
                parent: 1,
                id: 2,
                before: None
            }]
        );
    }

    #[test]
    fn removing_a_row_does_not_touch_the_others() {
        let mut tree = Tree::default();
        tree.replace(column(&[1, 2, 3]));
        assert_eq!(
            tree.replace(column(&[1, 3])),
            [Patch::Remove { parent: 1, id: 3 }]
        );
    }

    #[test]
    fn a_different_widget_replaces_the_node() {
        let mut tree = Tree::default();
        tree.replace(Column::new().child(Text::new("a")).into());
        let patches = tree.replace(Column::new().child(Button::new("a", ())).into());
        assert!(matches!(
            patches[..],
            [Patch::Remove { id: 2, .. }, Patch::Insert { .. }]
        ));
    }

    #[test]
    fn an_animated_change_is_a_new_node_and_the_same_value_is_an_update() {
        let view = |count: u32, style: bool| -> Node<()> {
            let text = Text::new(count.to_string());
            let text = if style { text.caption() } else { text };
            Animated::changing(count.to_string(), Transition::Slide, text).into()
        };
        let mut tree = Tree::default();
        tree.replace(view(1, false));
        assert!(matches!(
            tree.replace(view(1, true))[..],
            [Patch::Update { id: 2, .. }]
        ));
        assert!(matches!(
            tree.replace(view(2, true))[..],
            [
                Patch::Remove { parent: 1, id: 2 },
                Patch::Insert { parent: 1, .. }
            ]
        ));
    }

    #[test]
    fn hidden_content_is_removed_and_comes_back() {
        let view = |visible: bool| -> Node<()> {
            Animated::visible(visible, Transition::Fade, Text::new("Saved").fill()).into()
        };
        let mut tree = Tree::default();
        let Patch::Root { node } = &tree.replace(view(false))[0] else {
            panic!("the first tree is whole");
        };
        assert_eq!((node.children.len(), node.fill), (0, false));
        let patches = tree.replace(view(true));
        assert!(matches!(
            patches[..],
            [Patch::Update { fill: true, .. }, Patch::Insert { .. }]
        ));
        let json = serde_json::to_value(&patches[0]).unwrap();
        assert_eq!(
            json["widget"],
            serde_json::json!({ "type": "animated", "transition": "fade" })
        );
    }

    #[test]
    fn duplicate_keys_still_give_the_right_tree() {
        let mut tree = Tree::default();
        let mut screen = None;
        for keys in [&[1, 1, 2][..], &[2, 1, 1, 1], &[1, 2]] {
            apply(&mut screen, tree.replace(column(keys)));
            assert_eq!(screen, tree.root.as_ref().map(Mounted::to_wire));
        }
    }

    /// Random trees, compared with what a renderer ends up with.
    #[test]
    fn patches_always_lead_to_the_new_tree() {
        struct Random(u64);
        impl Random {
            fn below(&mut self, n: u64) -> u64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                self.0 % n
            }
            fn tree(&mut self, depth: u32) -> Node<()> {
                let mut keys: Vec<u64> = (0..8).collect();
                let mut column = Column::new();
                for _ in 0..self.below(8) {
                    let index = usize::try_from(self.below(keys.len() as u64)).unwrap();
                    let key = keys.swap_remove(index);
                    let child: Node<()> = match self.below(4) {
                        0 if depth > 0 => self.tree(depth - 1),
                        1 => Button::new(self.below(3).to_string(), ()).into(),
                        _ => Text::new(self.below(3).to_string()).into(),
                    };
                    column = if self.below(4) == 0 {
                        column.child(child)
                    } else {
                        column.child(child.key(key.to_string()))
                    };
                }
                column.into()
            }
        }
        fn same(wire: &WireNode, node: &WireNode) -> bool {
            wire.widget == node.widget
                && wire.children.len() == node.children.len()
                && wire
                    .children
                    .iter()
                    .zip(&node.children)
                    .all(|(a, b)| same(a, b))
        }

        let mut random = Random(0x9E37_79B9_7F4A_7C15);
        let mut tree = Tree::default();
        let mut screen = None;
        for _ in 0..2_000 {
            let seed = random.0;
            let expected = Tree::default().mount(random.tree(3)).to_wire();
            apply(&mut screen, tree.replace(Random(seed).tree(3)));

            let screen = screen.as_ref().unwrap();
            assert!(same(screen, &expected));
            assert_eq!(
                Some(screen),
                tree.root.as_ref().map(Mounted::to_wire).as_ref()
            );
        }
    }
}
