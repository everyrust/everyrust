//! Write your app's UI in Rust and have it drawn by the platform's own
//! components.
//!
//! An app's `view` returns a tree of [`Node`]s that say what a screen *means*
//! (a title, a primary button, a list), not how it looks. [`UiRuntime`] compares
//! each new tree with the last one and produces a small list of [`Patch`]es. A
//! native renderer applies those patches to real platform controls and sends
//! user actions back as [`UiEvent`]s.
//!
//! ```
//! use everyrust_core::{App, Command, render::render};
//! use everyrust_ui::prelude::*;
//!
//! #[derive(Default)]
//! struct Counter;
//!
//! #[derive(Clone)]
//! enum Event {
//!     Increment,
//! }
//!
//! impl App for Counter {
//!     type Event = Event;
//!     type Model = i32;
//!     type ViewModel = Node<Event>;
//!     type Effect = UiEffect;
//!
//!     fn update(&self, event: Event, model: &mut i32) -> Command<UiEffect, Event> {
//!         match event {
//!             Event::Increment => *model += 1,
//!         }
//!         render()
//!     }
//!
//!     fn view(&self, model: &i32) -> Node<Event> {
//!         Column::new()
//!             .child(Text::new(format!("Count: {model}")).title())
//!             .child(Button::new("Add", Event::Increment).primary())
//!             .into()
//!     }
//! }
//!
//! let mut ui = UiRuntime::<Counter>::default();
//! assert_eq!(ui.start().len(), 1); // the whole first screen
//! ```

mod diff;
mod ffi;
mod node;
mod runtime;

#[cfg(target_os = "android")]
#[doc(hidden)]
pub use jni;

pub use diff::{NodeId, Patch, WireNode};
pub use ffi::Host;
pub use node::{
    Button, ButtonStyle, Column, Icon, IconName, List, Navigation, Node, Row, Screen, Tabs, Text,
    TextField, TextStyle, View, Widget,
};
pub use runtime::{Action, UiEffect, UiError, UiEvent, UiRuntime, Update};

/// Everything an app needs to describe its UI.
pub mod prelude {
    pub use crate::{
        Button, Column, Icon, IconName, List, Navigation, Node, Row, Screen, Tabs, Text, TextField,
        UiEffect, UiRuntime, View,
    };
}
