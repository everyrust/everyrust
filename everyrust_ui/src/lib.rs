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

mod date;
mod diff;
mod effects;
mod ffi;
mod link;
mod message;
mod node;
mod phase;
pub mod plugin;
mod replay;
mod runtime;
mod secure;
mod theme;
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub mod web;
mod width;

#[cfg(target_os = "android")]
#[doc(hidden)]
pub use jni;
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub use wasm_bindgen;

pub use everyrust_db as database;
pub use everyrust_db::{Database, DatabaseError, Statement, params};
pub use everyrust_http as http;
pub use everyrust_kv as storage;

pub use date::{Clock, ClockOperation, Date, Days, Now, ParseDateError, Time};
pub use diff::{NodeId, Patch, WireNode};
pub use ffi::Host;
pub use link::{Link, ParseLinkError};
pub use message::{Message, MessageOperation};
pub use node::{
    Accordion, Alert, Align, Animated, Button, ButtonStyle, Card, Checkbox, Column, DatePicker,
    DateRangePicker, FieldKind, Gap, Grid, Icon, IconName, Image, ImageSize, ImageSource, List,
    MultiSelect, Navigation, Node, Row, RowAction, Screen, Select, Stepper, Tabs, Text, TextField,
    TextStyle, TimePicker, Toggle, Transition, Video, View, Widget,
};
pub use phase::{BackgroundTime, Phase};
pub use runtime::{Action, UiEffect, UiError, UiEvent, UiRuntime, Update};
pub use secure::{SecureStorage, SecureStorageError, SecureStorageOperation};
pub use theme::{Color, Corners, Theme};
pub use width::Width;

/// Calls APIs: `Http::get(url).expect_json::<T>().build().then_send(Event::Loaded)`.
///
/// iOS and Android allow only `https` URLs, unless the app's own settings say
/// otherwise. In a browser, the server has to allow the request with CORS headers.
pub type Http<Event> = everyrust_http::Http<UiEffect, Event>;

/// Keeps bytes on the device: `Storage::set(key, bytes).then_send(Event::Saved)`.
///
/// Operations are done in the order in which the app asks for them. The data is
/// private to the app but not encrypted by it, so keep passwords and tokens in
/// [`SecureStorage`] and not here.
pub type Storage<Event> = everyrust_kv::KeyValue<UiEffect, Event>;

/// Everything an app needs to describe its UI, and to use HTTP, storage, a database, the clock
/// and short messages.
pub mod prelude {
    pub use crate::{
        Accordion, Alert, Align, Animated, BackgroundTime, Button, Card, Checkbox, Clock, Color,
        Column, Corners, Database, Date, DatePicker, DateRangePicker, FieldKind, Gap, Grid, Http,
        Icon, IconName, Image, Link, List, Message, MultiSelect, Navigation, Node, Phase, Row,
        Screen, SecureStorage, Select, Statement, Stepper, Storage, Tabs, Text, TextField, Theme,
        Time, TimePicker, Toggle, Transition, UiEffect, UiRuntime, Video, View, Width, params,
    };
}
