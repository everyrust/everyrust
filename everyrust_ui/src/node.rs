use std::borrow::Cow;
use std::fmt;
use std::ops::{Bound, RangeBounds, RangeInclusive};

use crate::date::{Date, Days, Time};
use std::sync::Arc;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Serialize, Serializer};

/// What a node is, and everything a renderer needs to know to draw it.
///
/// Children and event handlers are not part of the widget. They live on the
/// [`Node`].
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[non_exhaustive]
pub enum Widget {
    /// Drawn by a [`plugin`](crate::plugin). The input is JSON.
    Plugin {
        name: String,
        input: String,
        #[cfg(target_arch = "wasm32")]
        #[serde(skip)]
        web: crate::plugin::WebView,
    },
    Text {
        value: String,
        style: TextStyle,
    },
    /// The platform writes the day as the user does.
    DateText {
        value: Date,
        style: TextStyle,
    },
    /// The platform writes the time as the user does.
    TimeText {
        value: Time,
        style: TextStyle,
    },
    /// If the node has children they are the button's content, and `label` is
    /// what assistive technology reads.
    Button {
        label: String,
        icon: Option<IconName>,
        style: ButtonStyle,
        disabled: bool,
    },
    TextField {
        label: String,
        value: String,
        multiline: bool,
        kind: FieldKind,
        /// What is wrong with the text, for the user.
        error: Option<String>,
        /// What the user can choose instead of typing. `None` if the field never
        /// suggests anything.
        suggestions: Option<Vec<String>>,
    },
    Icon {
        name: IconName,
        label: String,
    },
    Row {
        gap: Gap,
        align: Align,
    },
    Column {
        gap: Gap,
        align: Align,
    },
    List {
        deletable: bool,
        /// What else the user can do with a row.
        actions: Vec<RowAction>,
    },
    /// Children are [`Widget::Tab`]s.
    Tabs {
        selected: usize,
    },
    Tab {
        title: String,
        icon: IconName,
        /// How many things wait there. Not shown if it is 0.
        badge: u32,
    },
    /// Children are [`Widget::Screen`]s, from the root to the visible one.
    Navigation,
    Screen {
        title: String,
    },
    /// The actions of the [`Widget::Screen`] that contains it.
    Toolbar,
    /// The search bar of the [`Widget::Screen`] that contains it.
    Search {
        label: String,
        value: String,
    },
    Image {
        source: ImageSource,
        label: String,
        size: ImageSize,
    },
    Video {
        url: String,
        label: String,
        width: u16,
        height: u16,
    },
    Toggle {
        label: String,
        on: bool,
    },
    Checkbox {
        label: String,
        on: bool,
    },
    Stepper {
        label: String,
        value: i32,
        min: i32,
        /// Never less than `min`.
        max: i32,
        /// The label is only for assistive technology.
        compact: bool,
    },
    DatePicker {
        label: String,
        value: Option<Date>,
        /// The first day that the user can choose.
        min: Option<Date>,
        /// The last one. Never before `min`.
        max: Option<Date>,
        /// What is wrong with the choice, for the user.
        error: Option<String>,
    },
    DateRangePicker {
        label: String,
        /// What the first and the last day are called, where each has its own field.
        names: [String; 2],
        value: Option<Days>,
        /// The first day that the user can choose.
        min: Option<Date>,
        /// The last one. Never before `min`.
        max: Option<Date>,
        /// What is wrong with the choice, for the user.
        error: Option<String>,
    },
    TimePicker {
        label: String,
        value: Option<Time>,
        /// What is wrong with the choice, for the user.
        error: Option<String>,
    },
    Select {
        label: String,
        options: Vec<String>,
        selected: Option<usize>,
        /// What is wrong with the choice, for the user.
        error: Option<String>,
    },
    MultiSelect {
        label: String,
        options: Vec<String>,
        /// In the order of the options.
        selected: Vec<usize>,
        /// What is wrong with the choice, for the user.
        error: Option<String>,
    },
    /// Its child is the content.
    Card {
        /// What a press does, if the user can press the card.
        press: Option<String>,
    },
    /// Children are [`Widget::Section`]s.
    Accordion,
    /// Its child is the content, also while the section is closed.
    Section {
        title: String,
        open: bool,
    },
    Grid {
        columns: u8,
        gap: Gap,
    },
    /// Only in a [`Widget::Grid`]. Its child takes this many columns, or all of them if
    /// the grid has fewer.
    Cell {
        columns: u8,
    },
    /// Its child comes, goes and changes with an animation of the platform. It has no child
    /// while nothing is shown.
    Animated {
        transition: Transition,
    },
    /// In front of the [`Widget::Screen`] that contains it. Its child is a screen.
    Sheet,
    /// In front of the [`Widget::Screen`] that contains it. Its children are buttons.
    Alert {
        title: String,
        message: String,
        /// The label of the button that only closes the alert.
        close: String,
    },
}

/// A button for each row of a [`List`]. See [`List::action`].
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct RowAction {
    pub label: String,
    pub icon: IconName,
}

/// Where an [`Image`] comes from. In JSON it is a URL in both cases.
#[derive(Clone, PartialEq, Eq)]
pub enum ImageSource {
    Url(String),
    /// A PNG, JPEG, GIF or WebP file that is a part of the app.
    Embedded(&'static [u8]),
}

impl ImageSource {
    pub(crate) fn url(&self) -> Cow<'_, str> {
        match self {
            Self::Url(url) => url.into(),
            Self::Embedded(bytes) => {
                let kind = match bytes {
                    [0xFF, 0xD8, ..] => "jpeg",
                    [b'G', b'I', b'F', ..] => "gif",
                    [b'R', b'I', b'F', b'F', ..] => "webp",
                    _ => "png",
                };
                let data = BASE64_STANDARD.encode(bytes);
                format!("data:image/{kind};base64,{data}").into()
            }
        }
    }
}

impl fmt::Debug for ImageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(url) => f.debug_tuple("Url").field(url).finish(),
            Self::Embedded(bytes) => write!(f, "Embedded({} bytes)", bytes.len()),
        }
    }
}

impl Serialize for ImageSource {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.url())
    }
}

impl From<&str> for ImageSource {
    fn from(url: &str) -> Self {
        Self::Url(url.into())
    }
}

impl From<&String> for ImageSource {
    fn from(url: &String) -> Self {
        Self::Url(url.into())
    }
}

impl From<String> for ImageSource {
    fn from(url: String) -> Self {
        Self::Url(url)
    }
}

/// For `include_bytes!`.
impl<const N: usize> From<&'static [u8; N]> for ImageSource {
    fn from(file: &'static [u8; N]) -> Self {
        Self::Embedded(file)
    }
}

/// How much room an [`Image`] has. It is the same before the image is loaded, so that
/// nothing jumps.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ImageSize {
    /// A small square, for a row of a list.
    Small,
    /// A square.
    Medium,
    /// All the free width, and as high as `width` to `height` makes it.
    Wide { width: u16, height: u16 },
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextStyle {
    Title,
    Headline,
    #[default]
    Body,
    Caption,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ButtonStyle {
    #[default]
    Standard,
    /// The main action of a screen.
    Primary,
    /// An action that destroys something.
    Destructive,
}

/// What a [`TextField`] is for. The platform picks the keyboard, and can offer to fill in
/// what it knows about the user. It is only a help: the user can still enter any text, so
/// check it.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum FieldKind {
    #[default]
    Text,
    /// The full name of a person.
    Name,
    Email,
    Phone,
    /// Where someone lives, without the name.
    Address,
    /// Digits, and what separates decimals in the user's country.
    Number,
}

/// How the content of an [`Animated`] comes and goes. The platform decides how long it takes
/// and how it moves, and moves less if the user asked for that.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Transition {
    /// It becomes visible, or invisible.
    #[default]
    Fade,
    /// It comes in from below, and leaves at the top, such as a number that goes up.
    Slide,
    /// It grows from its middle, and shrinks.
    Scale,
}

/// The space between the children of a [`Row`] or [`Column`].
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Gap {
    None,
    /// For things that belong together, such as a name and its price.
    Small,
    /// What the platform uses between controls.
    #[default]
    Standard,
    /// Between groups.
    Large,
}

/// Where the children of a [`Row`] or [`Column`] are. The start is the left side, or the
/// right side in languages such as Arabic.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Start,
    Center,
    End,
}

/// An icon by meaning. Each renderer picks the platform's own symbol.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum IconName {
    Add,
    Cart,
    /// Hides what [`IconName::Expand`] shows.
    Collapse,
    Delete,
    Edit,
    /// Shows more below it.
    Expand,
    Filter,
    List,
    Note,
    Search,
    Settings,
    Star,
}

type With<T, Event> = Box<dyn Fn(T) -> Event + Send + Sync>;

/// Makes an event of the JSON from the view of a plugin.
type ReadOutput<Event> = Box<dyn Fn(&str) -> serde_json::Result<Event> + Send + Sync>;

/// Turns what the user did into one of the app's events.
pub enum Handler<Event> {
    Press(Box<dyn Fn() -> Event + Send + Sync>),
    Field {
        change: With<String, Event>,
        /// Receives the index of a suggestion.
        choose: Option<With<usize, Event>>,
    },
    Select(With<usize, Event>),
    MultiSelect(With<Vec<usize>, Event>),
    Back(With<usize, Event>),
    /// Both receive the key of the row.
    Rows {
        delete: Option<With<String, Event>>,
        actions: Vec<With<String, Event>>,
    },
    Toggle(With<bool, Event>),
    Step(With<i32, Event>),
    Date(With<Date, Event>),
    Dates(With<RangeInclusive<Date>, Event>),
    Time(With<Time, Event>),
    Close(Box<dyn Fn() -> Event + Send + Sync>),
    /// Receives JSON, which the plugin can have got wrong.
    Plugin(ReadOutput<Event>),
}

/// One element of the UI tree.
pub struct Node<Event> {
    pub(crate) key: Option<String>,
    pub(crate) widget: Widget,
    pub(crate) fill: bool,
    pub(crate) handler: Option<Handler<Event>>,
    pub(crate) children: Vec<Self>,
}

impl<Event> Node<Event> {
    pub(crate) const fn new(widget: Widget) -> Self {
        Self {
            key: None,
            widget,
            fill: false,
            handler: None,
            children: Vec::new(),
        }
    }

    /// The widget this node draws. Useful in tests of an app's `view`.
    #[must_use]
    pub const fn widget(&self) -> &Widget {
        &self.widget
    }

    /// Whether the node takes all the free width. See [`View::fill`].
    #[must_use]
    pub const fn fills(&self) -> bool {
        self.fill
    }

    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

impl<Event> fmt::Debug for Node<Event> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("key", &self.key)
            .field("widget", &self.widget)
            .field("fill", &self.fill)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

/// Anything that can be placed in the UI tree.
pub trait View<Event>: Into<Node<Event>> {
    /// Give this node an identity among its siblings.
    ///
    /// Use a key that is unique within the parent for items that can be added,
    /// removed or reordered. The native control, with its focus and scroll
    /// position, then follows the item and not its position.
    fn key(self, key: impl Into<String>) -> Node<Event> {
        let mut node = self.into();
        node.key = Some(key.into());
        node
    }

    /// Take all the free width.
    ///
    /// In a [`Row`] this pushes what comes next to the other side, and children that
    /// fill share the width equally. A row or column with a child that fills also
    /// fills. A [`TextField`], a [`DatePicker`], a [`DateRangePicker`], a [`TimePicker`], a [`Select`], a
    /// [`MultiSelect`], a [`Toggle`], a
    /// [`Checkbox`], a [`Card`], a [`Grid`], a wide [`Image`], a [`Video`], a [`List`] and
    /// a button with content always do.
    fn fill(self) -> Node<Event> {
        let mut node = self.into();
        node.fill = true;
        node
    }
}

impl<Event, T: Into<Node<Event>>> View<Event> for T {}

#[derive(Debug, Clone)]
pub struct Text {
    value: TextValue,
    style: TextStyle,
}

#[derive(Debug, Clone)]
enum TextValue {
    Text(String),
    Date(Date),
    Time(Time),
}

impl Text {
    pub fn new(value: impl Into<String>) -> Self {
        Self::with(TextValue::Text(value.into()))
    }

    /// A day as the user writes it, such as "24 Dec 2026" or "Dec 24, 2026". The platform
    /// knows the user's language and country.
    #[must_use]
    pub const fn date(date: Date) -> Self {
        Self::with(TextValue::Date(date))
    }

    /// A time as the user writes it, such as "14:30" or "2:30 PM".
    #[must_use]
    pub const fn time(time: Time) -> Self {
        Self::with(TextValue::Time(time))
    }

    const fn with(value: TextValue) -> Self {
        Self {
            value,
            style: TextStyle::Body,
        }
    }

    #[must_use]
    pub const fn title(mut self) -> Self {
        self.style = TextStyle::Title;
        self
    }

    #[must_use]
    pub const fn headline(mut self) -> Self {
        self.style = TextStyle::Headline;
        self
    }

    #[must_use]
    pub const fn caption(mut self) -> Self {
        self.style = TextStyle::Caption;
        self
    }
}

impl<Event> From<Text> for Node<Event> {
    fn from(text: Text) -> Self {
        let style = text.style;
        Self::new(match text.value {
            TextValue::Text(value) => Widget::Text { value, style },
            TextValue::Date(value) => Widget::DateText { value, style },
            TextValue::Time(value) => Widget::TimeText { value, style },
        })
    }
}

#[derive(Debug, Clone)]
pub struct Icon {
    name: IconName,
    label: String,
}

impl Icon {
    /// `label` is what assistive technology reads. Leave it empty if the icon is
    /// only decoration.
    pub fn new(name: IconName, label: impl Into<String>) -> Self {
        Self {
            name,
            label: label.into(),
        }
    }
}

impl<Event> From<Icon> for Node<Event> {
    fn from(icon: Icon) -> Self {
        Self::new(Widget::Icon {
            name: icon.name,
            label: icon.label,
        })
    }
}

/// A picture, cropped to its [size](ImageSize).
#[derive(Debug, Clone)]
pub struct Image {
    source: ImageSource,
    label: String,
    size: ImageSize,
}

impl Image {
    /// `source` is an `https` URL, or `include_bytes!` of a file that is a part of the
    /// app. `label` is what assistive technology reads. Leave it empty if the image is
    /// only decoration.
    pub fn new(source: impl Into<ImageSource>, label: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            label: label.into(),
            size: ImageSize::Wide {
                width: 3,
                height: 2,
            },
        }
    }

    /// A small square, for a row of a list.
    #[must_use]
    pub const fn small(mut self) -> Self {
        self.size = ImageSize::Small;
        self
    }

    /// A square.
    #[must_use]
    pub const fn medium(mut self) -> Self {
        self.size = ImageSize::Medium;
        self
    }

    /// All the free width, in this shape. The default is `ratio(3, 2)`.
    ///
    /// # Panics
    ///
    /// Panics if a number is 0.
    #[must_use]
    pub const fn ratio(mut self, width: u16, height: u16) -> Self {
        assert!(
            width > 0 && height > 0,
            "an image needs a width and a height"
        );
        self.size = ImageSize::Wide { width, height };
        self
    }
}

/// A video, in the player of the platform with its own buttons.
///
/// It starts when the user presses play. The app doesn't know how far it is.
#[derive(Debug, Clone)]
pub struct Video {
    url: String,
    label: String,
    width: u16,
    height: u16,
}

impl Video {
    /// `url` is an `https` URL of a file that every platform can play, such as MP4 with
    /// H.264. `label` is what assistive technology reads.
    pub fn new(url: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            label: label.into(),
            width: 16,
            height: 9,
        }
    }

    /// The shape of the player, which takes all the free width. The default is `ratio(16, 9)`.
    /// A video with another shape has black bars.
    ///
    /// # Panics
    ///
    /// Panics if a number is 0.
    #[must_use]
    pub const fn ratio(mut self, width: u16, height: u16) -> Self {
        assert!(
            width > 0 && height > 0,
            "a video needs a width and a height"
        );
        self.width = width;
        self.height = height;
        self
    }
}

impl<Event> From<Video> for Node<Event> {
    fn from(video: Video) -> Self {
        let mut node = Self::new(Widget::Video {
            url: video.url,
            label: video.label,
            width: video.width,
            height: video.height,
        });
        node.fill = true;
        node
    }
}

impl<Event> From<Image> for Node<Event> {
    fn from(image: Image) -> Self {
        let mut node = Self::new(Widget::Image {
            source: image.source,
            label: image.label,
            size: image.size,
        });
        node.fill = matches!(image.size, ImageSize::Wide { .. });
        node
    }
}

/// A switch that is on or off, with its label.
pub struct Toggle<Event> {
    label: String,
    on: bool,
    on_change: With<bool, Event>,
}

impl<Event> Toggle<Event> {
    /// A switch that always shows `on`. `on_change` receives what the user wants.
    pub fn new(
        label: impl Into<String>,
        on: bool,
        on_change: impl Fn(bool) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on,
            on_change: Box::new(on_change),
        }
    }
}

impl<Event> From<Toggle<Event>> for Node<Event> {
    fn from(toggle: Toggle<Event>) -> Self {
        let mut node = Self::new(Widget::Toggle {
            label: toggle.label,
            on: toggle.on,
        });
        node.handler = Some(Handler::Toggle(toggle.on_change));
        node.fill = true;
        node
    }
}

/// A box that the user can check, such as to agree, or to choose several things.
///
/// Use a [`Toggle`] for a setting that changes something at once.
pub struct Checkbox<Event> {
    label: String,
    on: bool,
    on_change: With<bool, Event>,
}

impl<Event> Checkbox<Event> {
    /// A box that always shows `on`. `on_change` receives what the user wants.
    pub fn new(
        label: impl Into<String>,
        on: bool,
        on_change: impl Fn(bool) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on,
            on_change: Box::new(on_change),
        }
    }
}

impl<Event> From<Checkbox<Event>> for Node<Event> {
    fn from(checkbox: Checkbox<Event>) -> Self {
        let mut node = Self::new(Widget::Checkbox {
            label: checkbox.label,
            on: checkbox.on,
        });
        node.handler = Some(Handler::Toggle(checkbox.on_change));
        node.fill = true;
        node
    }
}

/// A small number, with buttons for one less and one more.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { GuestsChanged(i32) }
/// # let stepper: Node<Event> =
/// Stepper::new("Guests", 2, 1..=8, Event::GuestsChanged)
/// # .into();
/// ```
pub struct Stepper<Event> {
    label: String,
    value: i32,
    range: RangeInclusive<i32>,
    is_compact: bool,
    on_change: With<i32, Event>,
}

impl<Event> Stepper<Event> {
    /// Always shows `value`. `on_change` receives a number in `range`, also if `value`
    /// is not in it.
    pub fn new(
        label: impl Into<String>,
        value: i32,
        range: RangeInclusive<i32>,
        on_change: impl Fn(i32) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            value,
            range,
            is_compact: false,
            on_change: Box::new(on_change),
        }
    }

    /// Without the label, for a place where it is clear what the number is, such as next
    /// to the name in a row. A screen reader still says the label.
    #[must_use]
    pub const fn compact(mut self) -> Self {
        self.is_compact = true;
        self
    }
}

impl<Event> From<Stepper<Event>> for Node<Event> {
    fn from(stepper: Stepper<Event>) -> Self {
        let (min, max) = stepper.range.into_inner();
        let mut node = Self::new(Widget::Stepper {
            label: stepper.label,
            value: stepper.value,
            min,
            max: max.max(min),
            compact: stepper.is_compact,
        });
        node.handler = Some(Handler::Step(stepper.on_change));
        node.fill = !stepper.is_compact;
        node
    }
}

/// The date picker of the platform.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { DayChosen(Date) }
/// # let today = Date::new(2026, 12, 24).unwrap();
/// # let day = None;
/// # let picker: Node<Event> =
/// DatePicker::new("Delivery day", day, Event::DayChosen)
///     .range(today.add_days(1)..=today.add_days(30))
/// # .into();
/// ```
pub struct DatePicker<Event> {
    label: String,
    value: Option<Date>,
    min: Option<Date>,
    max: Option<Date>,
    error: Option<String>,
    on_change: With<Date, Event>,
}

impl<Event> DatePicker<Event> {
    /// Always shows `value`, or that nothing is chosen yet. The user can choose another day
    /// but not go back to none.
    pub fn new(
        label: impl Into<String>,
        value: Option<Date>,
        on_change: impl Fn(Date) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            value,
            min: None,
            max: None,
            error: None,
            on_change: Box::new(on_change),
        }
    }

    /// The days that the user can choose: `today..`, `..=today` or `first..=last`. The
    /// event never has another day, also if the value is not one of them.
    #[must_use]
    pub fn range(mut self, days: impl RangeBounds<Date>) -> Self {
        (self.min, self.max) = limits(&days);
        self
    }

    /// Says below the picker what is wrong, as in a [`TextField`].
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> From<DatePicker<Event>> for Node<Event> {
    fn from(picker: DatePicker<Event>) -> Self {
        let mut node = Self::new(Widget::DatePicker {
            label: picker.label,
            value: picker.value,
            min: picker.min,
            max: picker.max,
            error: picker.error,
        });
        node.handler = Some(Handler::Date(picker.on_change));
        node.fill = true;
        node
    }
}

/// The first and the last day in `days`. The last one is never before the first.
fn limits(days: &impl RangeBounds<Date>) -> (Option<Date>, Option<Date>) {
    let min = match days.start_bound() {
        Bound::Included(day) => Some(*day),
        Bound::Excluded(day) => Some(day.add_days(1)),
        Bound::Unbounded => None,
    };
    let max = match days.end_bound() {
        Bound::Included(day) => Some(*day),
        Bound::Excluded(day) => Some(day.add_days(-1)),
        Bound::Unbounded => None,
    };
    (min, max.map(|max| min.map_or(max, |min| max.max(min))))
}

/// A first and a last day, such as for a journey.
///
/// Material has a calendar for this. iOS and browsers have none, so there it is two of their
/// date pickers, and the last day can't be before the first.
///
/// ```
/// # use std::ops::RangeInclusive;
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { StayChosen(RangeInclusive<Date>) }
/// # let today = Date::new(2026, 12, 24).unwrap();
/// # let stay = None;
/// # let picker: Node<Event> =
/// DateRangePicker::new("Your stay", stay, Event::StayChosen)
///     .names("Arrival", "Departure")
///     .range(today..)
/// # .into();
/// ```
pub struct DateRangePicker<Event> {
    label: String,
    names: [String; 2],
    value: Option<Days>,
    min: Option<Date>,
    max: Option<Date>,
    error: Option<String>,
    on_change: With<RangeInclusive<Date>, Event>,
}

impl<Event> DateRangePicker<Event> {
    /// Always shows `value`, or that nothing is chosen yet. Both days can be the same. With
    /// two date pickers, they are until the user has chosen the other one too.
    pub fn new(
        label: impl Into<String>,
        value: Option<RangeInclusive<Date>>,
        on_change: impl Fn(RangeInclusive<Date>) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            names: ["First day".into(), "Last day".into()],
            value: value.map(|days| Days {
                first: *days.start(),
                last: *days.end().max(days.start()),
            }),
            min: None,
            max: None,
            error: None,
            on_change: Box::new(on_change),
        }
    }

    /// What the two days are called, if not "First day" and "Last day". Material's calendar
    /// has its own words.
    #[must_use]
    pub fn names(mut self, first: impl Into<String>, last: impl Into<String>) -> Self {
        self.names = [first.into(), last.into()];
        self
    }

    /// The days that the user can choose, as in a [`DatePicker`].
    #[must_use]
    pub fn range(mut self, days: impl RangeBounds<Date>) -> Self {
        (self.min, self.max) = limits(&days);
        self
    }

    /// Says below the picker what is wrong, as in a [`TextField`].
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> From<DateRangePicker<Event>> for Node<Event> {
    fn from(picker: DateRangePicker<Event>) -> Self {
        let mut node = Self::new(Widget::DateRangePicker {
            label: picker.label,
            names: picker.names,
            value: picker.value,
            min: picker.min,
            max: picker.max,
            error: picker.error,
        });
        node.handler = Some(Handler::Dates(picker.on_change));
        node.fill = true;
        node
    }
}

/// The time picker of the platform. For a day and a time, put it next to a [`DatePicker`].
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { AlarmChanged(Time) }
/// # let picker: Node<Event> =
/// TimePicker::new("Alarm", Time::new(6, 30), Event::AlarmChanged)
/// # .into();
/// ```
pub struct TimePicker<Event> {
    label: String,
    value: Option<Time>,
    error: Option<String>,
    on_change: With<Time, Event>,
}

impl<Event> TimePicker<Event> {
    /// Always shows `value`, or that nothing is chosen yet. The user can choose another
    /// time but not go back to none.
    pub fn new(
        label: impl Into<String>,
        value: Option<Time>,
        on_change: impl Fn(Time) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            value,
            error: None,
            on_change: Box::new(on_change),
        }
    }

    /// Says below the picker what is wrong, as in a [`TextField`].
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> From<TimePicker<Event>> for Node<Event> {
    fn from(picker: TimePicker<Event>) -> Self {
        let mut node = Self::new(Widget::TimePicker {
            label: picker.label,
            value: picker.value,
            error: picker.error,
        });
        node.handler = Some(Handler::Time(picker.on_change));
        node.fill = true;
        node
    }
}

/// A menu to choose one of a few options.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { SizeChosen(usize) }
/// # let size = None;
/// # let select: Node<Event> =
/// Select::new("Size", ["Small", "Large"], size, Event::SizeChosen)
/// # .into();
/// ```
pub struct Select<Event> {
    label: String,
    options: Vec<String>,
    selected: Option<usize>,
    error: Option<String>,
    on_change: With<usize, Event>,
}

impl<Event> Select<Event> {
    /// A menu that always shows the option with the index `selected`, or nothing.
    /// `on_select` receives the index of what the user wants.
    pub fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: Option<usize>,
        on_select: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        let options: Vec<_> = options.into_iter().map(Into::into).collect();
        Self {
            label: label.into(),
            selected: selected.filter(|index| *index < options.len()),
            options,
            error: None,
            on_change: Box::new(on_select),
        }
    }

    /// Says below the menu what is wrong, as in a [`TextField`].
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> From<Select<Event>> for Node<Event> {
    fn from(select: Select<Event>) -> Self {
        let mut node = Self::new(Widget::Select {
            label: select.label,
            options: select.options,
            selected: select.selected,
            error: select.error,
        });
        node.handler = Some(Handler::Select(select.on_change));
        node.fill = true;
        node
    }
}

/// A menu to choose any number of options. It stays open until the user closes it.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { ExtrasChosen(Vec<usize>) }
/// # let extras = vec![];
/// # let select: Node<Event> =
/// MultiSelect::new("Extras", ["Milk", "Sugar", "Ginger"], extras, Event::ExtrasChosen)
/// # .into();
/// ```
pub struct MultiSelect<Event> {
    label: String,
    options: Vec<String>,
    selected: Vec<usize>,
    error: Option<String>,
    on_change: With<Vec<usize>, Event>,
}

impl<Event> MultiSelect<Event> {
    /// A menu that always shows the options with the indexes `selected`. `on_change`
    /// receives all indexes that the user wants, from low to high.
    pub fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: impl IntoIterator<Item = usize>,
        on_change: impl Fn(Vec<usize>) -> Event + Send + Sync + 'static,
    ) -> Self {
        let options: Vec<_> = options.into_iter().map(Into::into).collect();
        let mut selected: Vec<_> = selected
            .into_iter()
            .filter(|index| *index < options.len())
            .collect();
        selected.sort_unstable();
        selected.dedup();
        Self {
            label: label.into(),
            options,
            selected,
            error: None,
            on_change: Box::new(on_change),
        }
    }

    /// Says below the menu what is wrong, as in a [`TextField`].
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> From<MultiSelect<Event>> for Node<Event> {
    fn from(select: MultiSelect<Event>) -> Self {
        let mut node = Self::new(Widget::MultiSelect {
            label: select.label,
            options: select.options,
            selected: select.selected,
            error: select.error,
        });
        node.handler = Some(Handler::MultiSelect(select.on_change));
        node.fill = true;
        node
    }
}

/// A surface around things that belong together.
pub struct Card<Event> {
    content: Node<Event>,
    press: Option<(String, Event)>,
}

impl<Event> Card<Event> {
    pub fn new(content: impl View<Event>) -> Self {
        Self {
            content: content.into(),
            press: None,
        }
    }

    /// Sends `event` when the user presses the card. Assistive technology reads `label`.
    /// Put no buttons or fields in such a card.
    #[must_use]
    pub fn on_press(mut self, label: impl Into<String>, event: Event) -> Self {
        self.press = Some((label.into(), event));
        self
    }
}

impl<Event: Clone + Send + Sync + 'static> From<Card<Event>> for Node<Event> {
    fn from(card: Card<Event>) -> Self {
        let (label, event) = card.press.unzip();
        let mut node = Self::new(Widget::Card { press: label });
        node.handler = event.map(|event| Handler::Press(Box::new(move || event.clone()) as Box<_>));
        node.fill = true;
        node.children.push(card.content);
        node
    }
}

/// Content that comes, goes or changes with an animation. The app says only what is shown,
/// and the platform draws each frame, with CSS in a browser.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # let (is_saved, count) = (true, 3);
/// # let saved: Node<()> =
/// Animated::visible(is_saved, Transition::Fade, Text::new("Saved"))
/// # .into();
/// # let count: Node<()> =
/// Animated::changing(count.to_string(), Transition::Slide, Text::new(format!("{count} packs")))
/// # .into();
/// ```
///
/// Use it for a change that the user should notice. Screens, sheets, alerts, sections and
/// rows of a list already move as the platform has it.
pub struct Animated<Event> {
    transition: Transition,
    content: Option<Node<Event>>,
}

impl<Event> Animated<Event> {
    /// Shows `content` while `visible` is true. It comes and goes with `transition`.
    pub fn visible(visible: bool, transition: Transition, content: impl View<Event>) -> Self {
        Self {
            transition,
            content: visible.then(|| content.into()),
        }
    }

    /// Each time `value` is another one, the new content takes the place of the old one with
    /// `transition`. Content that changes while `value` stays the same changes at once.
    pub fn changing(
        value: impl Into<String>,
        transition: Transition,
        content: impl View<Event>,
    ) -> Self {
        Self {
            transition,
            // Another key is another node, which the platform can animate.
            content: Some(content.key(value)),
        }
    }
}

impl<Event> From<Animated<Event>> for Node<Event> {
    fn from(animated: Animated<Event>) -> Self {
        let mut node = Self::new(Widget::Animated {
            transition: animated.transition,
        });
        node.fill = animated
            .content
            .as_ref()
            .is_some_and(|content| content.fill);
        node.children.extend(animated.content);
        node
    }
}

/// Children in columns of the same width, row by row. [`Card`]s in a row have the same
/// height.
///
/// All of it is drawn at once, so use a [`List`] for hundreds of things.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # let (width, teas) = (Width::Narrow, ["Green", "Black"]);
/// # let grid: Node<()> =
/// Grid::new(if width.is_wide() { 4 } else { 2 })
///     .children(teas.map(|tea| Card::new(Text::new(tea))))
/// # .into();
/// ```
pub struct Grid<Event> {
    columns: u8,
    gap: Gap,
    children: Vec<Node<Event>>,
}

impl<Event> Grid<Event> {
    /// A grid with this many columns, and at least one.
    #[must_use]
    pub const fn new(columns: u8) -> Self {
        Self {
            columns: if columns == 0 { 1 } else { columns },
            gap: Gap::Standard,
            children: Vec::new(),
        }
    }

    /// The space between the children, in both directions.
    #[must_use]
    pub const fn gap(mut self, gap: Gap) -> Self {
        self.gap = gap;
        self
    }

    #[must_use]
    pub fn child(mut self, child: impl View<Event>) -> Self {
        self.children.push(child.into());
        self
    }

    /// A child that takes several columns, or all of them if the grid has fewer. If there
    /// is no room for it in a row, it starts the next one.
    #[must_use]
    pub fn wide(mut self, columns: u8, child: impl View<Event>) -> Self {
        let mut cell = Node::new(Widget::Cell {
            columns: columns.max(1),
        });
        cell.fill = true;
        cell.children.push(child.into());
        self.children.push(cell);
        self
    }

    #[must_use]
    pub fn children<V: View<Event>>(mut self, children: impl IntoIterator<Item = V>) -> Self {
        self.children.extend(children.into_iter().map(Into::into));
        self
    }
}

impl<Event> From<Grid<Event>> for Node<Event> {
    fn from(grid: Grid<Event>) -> Self {
        let mut node = Self::new(Widget::Grid {
            columns: grid.columns,
            gap: grid.gap,
        });
        node.fill = true;
        node.children = grid.children;
        node
    }
}

/// A question or a message in front of a [`Screen`]. See [`Screen::alert`].
///
/// It is open as long as the app's view has it, so the app has to stop showing it after
/// each of its events.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { Kept, Deleted }
/// # let alert =
/// Alert::new("Delete this note?", "Keep", Event::Kept)
///     .message("You can't get it back.")
///     .action(Button::new("Delete", Event::Deleted).destructive())
/// # ;
/// ```
pub struct Alert<Event> {
    title: String,
    message: String,
    close: String,
    on_close: Event,
    actions: Vec<Node<Event>>,
}

impl<Event> Alert<Event> {
    /// `close` is the label of a button that is always there, such as "OK" or "Cancel".
    pub fn new(title: impl Into<String>, close: impl Into<String>, on_close: Event) -> Self {
        Self {
            title: title.into(),
            message: String::new(),
            close: close.into(),
            on_close,
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// Add another button. One or two are enough for a question.
    #[must_use]
    pub fn action(mut self, button: Button<Event>) -> Self
    where
        Event: Clone + Send + Sync + 'static,
    {
        self.actions.push(button.into());
        self
    }
}

impl<Event: Clone + Send + Sync + 'static> From<Alert<Event>> for Node<Event> {
    fn from(alert: Alert<Event>) -> Self {
        let event = alert.on_close;
        let mut node = Self::new(Widget::Alert {
            title: alert.title,
            message: alert.message,
            close: alert.close,
        });
        node.handler = Some(Handler::Close(Box::new(move || event.clone())));
        node.children = alert.actions;
        node
    }
}

pub struct Button<Event> {
    label: String,
    icon: Option<IconName>,
    style: ButtonStyle,
    disabled: bool,
    content: Option<Node<Event>>,
    event: Event,
}

impl<Event> Button<Event> {
    /// A button that sends `event` each time it is pressed.
    pub fn new(label: impl Into<String>, event: Event) -> Self {
        Self {
            label: label.into(),
            icon: None,
            style: ButtonStyle::Standard,
            disabled: false,
            content: None,
            event,
        }
    }

    #[must_use]
    pub const fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub const fn primary(mut self) -> Self {
        self.style = ButtonStyle::Primary;
        self
    }

    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.style = ButtonStyle::Destructive;
        self
    }

    /// While `disabled` is true, the button is gray and can't be pressed.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draw `content` in place of the label, for example in a list row.
    #[must_use]
    pub fn content(mut self, content: impl View<Event>) -> Self {
        self.content = Some(content.into());
        self
    }
}

impl<Event: Clone + Send + Sync + 'static> From<Button<Event>> for Node<Event> {
    fn from(button: Button<Event>) -> Self {
        let event = button.event;
        let mut node = Self::new(Widget::Button {
            label: button.label,
            icon: button.icon,
            style: button.style,
            disabled: button.disabled,
        });
        if !button.disabled {
            node.handler = Some(Handler::Press(Box::new(move || event.clone())));
        }
        node.fill = button.content.is_some();
        node.children.extend(button.content);
        node
    }
}

pub struct TextField<Event> {
    label: String,
    value: String,
    multiline: bool,
    kind: FieldKind,
    error: Option<String>,
    on_change: With<String, Event>,
    suggestions: Option<(Vec<String>, With<usize, Event>)>,
}

impl<Event> TextField<Event> {
    /// A field that always shows `value`. `on_change` receives the whole new
    /// text on every edit.
    pub fn new(
        label: impl Into<String>,
        value: impl Into<String>,
        on_change: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            multiline: false,
            kind: FieldKind::Text,
            error: None,
            on_change: Box::new(on_change),
            suggestions: None,
        }
    }

    /// Several lines. Such a field has no [suggestions](Self::suggestions).
    #[must_use]
    pub const fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    /// What the field is for, so that the user gets the right keyboard.
    #[must_use]
    pub const fn kind(mut self, kind: FieldKind) -> Self {
        self.kind = kind;
        self
    }

    /// Says below the field what is wrong. `None` and an empty text mean that all is
    /// well.
    #[must_use]
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.error = error.map(Into::into).filter(|error| !error.is_empty());
        self
    }
}

impl<Event> TextField<Event> {
    /// A list that floats below the field while the user types. The user can choose one
    /// of `options`, or ignore them.
    ///
    /// The app decides what fits the text, and gives a new list after each edit. An empty
    /// one is not shown. `on_choose` receives the index of an option. The text changes only
    /// if the app then changes it.
    ///
    /// ```
    /// # use everyrust_ui::prelude::*;
    /// # #[derive(Clone)] enum Event { TownChanged(String), TownChosen(usize) }
    /// # let (town, towns) = ("P", ["Paro", "Punakha"]);
    /// # let field: Node<Event> =
    /// TextField::new("Town", town, Event::TownChanged).suggestions(towns, Event::TownChosen)
    /// # .into();
    /// ```
    #[must_use]
    pub fn suggestions(
        mut self,
        options: impl IntoIterator<Item = impl Into<String>>,
        on_choose: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        let options = options.into_iter().map(Into::into).collect();
        self.suggestions = Some((options, Box::new(on_choose)));
        self
    }
}

impl<Event> From<TextField<Event>> for Node<Event> {
    fn from(field: TextField<Event>) -> Self {
        let (suggestions, choose) = field.suggestions.filter(|_| !field.multiline).unzip();
        let mut node = Self::new(Widget::TextField {
            label: field.label,
            value: field.value,
            multiline: field.multiline,
            kind: field.kind,
            error: field.error,
            suggestions,
        });
        node.handler = Some(Handler::Field {
            change: field.on_change,
            choose,
        });
        node.fill = true;
        node
    }
}

macro_rules! container {
    ($(#[$doc:meta])* $name:ident, $align:ident, $(#[$align_doc:meta])*) => {
        $(#[$doc])*
        pub struct $name<Event> {
            gap: Gap,
            align: Align,
            children: Vec<Node<Event>>,
        }

        impl<Event> $name<Event> {
            #[must_use]
            pub const fn new() -> Self {
                Self {
                    gap: Gap::Standard,
                    align: Align::$align,
                    children: Vec::new(),
                }
            }

            /// The space between the children.
            #[must_use]
            pub const fn gap(mut self, gap: Gap) -> Self {
                self.gap = gap;
                self
            }

            $(#[$align_doc])*
            #[must_use]
            pub const fn align(mut self, align: Align) -> Self {
                self.align = align;
                self
            }

            #[must_use]
            pub fn child(mut self, child: impl View<Event>) -> Self {
                self.children.push(child.into());
                self
            }

            #[must_use]
            pub fn children<V: View<Event>>(
                mut self,
                children: impl IntoIterator<Item = V>,
            ) -> Self {
                self.children.extend(children.into_iter().map(Into::into));
                self
            }
        }

        impl<Event> Default for $name<Event> {
            fn default() -> Self {
                Self::new()
            }
        }

        impl<Event> From<$name<Event>> for Node<Event> {
            fn from(container: $name<Event>) -> Self {
                let mut node = Self::new(Widget::$name {
                    gap: container.gap,
                    align: container.align,
                });
                // A column needs a width that its children can be in the center of.
                node.fill = container.children.iter().any(|child| child.fill)
                    || matches!(node.widget, Widget::Column { align, .. } if align != Align::Start);
                node.children = container.children;
                node
            }
        }
    };
}

container!(
    /// Children side by side.
    ///
    /// ```
    /// # use everyrust_ui::prelude::*;
    /// # let row: Node<()> =
    /// Row::new()
    ///     .child(Text::new("Apples: 3").fill())
    ///     .child(Button::new("Add", ()))
    /// # .into();
    /// ```
    ///
    /// Text that can be long should [fill](View::fill). Otherwise it can take the space
    /// of what comes next.
    Row,
    Center,
    /// Where the children are from top to bottom, if one is higher than another. The
    /// default is the center.
);
container!(
    /// Children from top to bottom.
    Column,
    Start,
    /// Where the children are from side to side. The default is the start. In the center
    /// or at the end, the column [fills](View::fill).
);

/// A scrolling list. Only the visible rows are drawn, so it can be long.
pub struct List<Event> {
    rows: Vec<Node<Event>>,
    on_delete: Option<With<String, Event>>,
    actions: Vec<(RowAction, With<String, Event>)>,
}

impl<Event> List<Event> {
    /// A list with one row for each item. `key` identifies an item, and has to
    /// be unique within the list.
    pub fn new<T, K: Into<String>, V: View<Event>>(
        items: impl IntoIterator<Item = T>,
        key: impl Fn(&T) -> K,
        row: impl Fn(T) -> V,
    ) -> Self {
        Self {
            rows: items
                .into_iter()
                .map(|item| {
                    let key = key(&item);
                    row(item).key(key)
                })
                .collect(),
            on_delete: None,
            actions: Vec::new(),
        }
    }

    /// Let the user delete rows with the platform's own gesture. The handler
    /// receives the key of the row.
    #[must_use]
    pub fn on_delete(mut self, event: impl Fn(String) -> Event + Send + Sync + 'static) -> Self {
        self.on_delete = Some(Box::new(event));
        self
    }

    /// Add a button to each row. On iOS, it is behind the row until the user swipes the
    /// row to the side. On Android, it is in a menu at the end of the row. In a browser, it
    /// is always visible. The handler receives the key of the row.
    ///
    /// There is room for two or three, with the one from [`on_delete`](Self::on_delete).
    /// Many people never find them, so put the action in another place too.
    #[must_use]
    pub fn action(
        mut self,
        label: impl Into<String>,
        icon: IconName,
        event: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Self {
        let label = label.into();
        self.actions
            .push((RowAction { label, icon }, Box::new(event)));
        self
    }
}

impl<Event> From<List<Event>> for Node<Event> {
    fn from(list: List<Event>) -> Self {
        let (actions, events) = list.actions.into_iter().unzip();
        let mut node = Self::new(Widget::List {
            deletable: list.on_delete.is_some(),
            actions,
        });
        node.handler = Some(Handler::Rows {
            delete: list.on_delete,
            actions: events,
        });
        node.fill = true;
        node.children = list.rows;
        node
    }
}

/// Sections with a title that open and close, such as questions and answers.
///
/// ```
/// # use everyrust_ui::prelude::*;
/// # #[derive(Clone)] enum Event { SectionChanged(Option<usize>) }
/// # let open = None;
/// # let accordion: Node<Event> =
/// Accordion::new(open, Event::SectionChanged)
///     .section("Delivery", Text::new("It takes two days."))
///     .section("Returns", Text::new("Send it back in 30 days."))
/// # .into();
/// ```
pub struct Accordion<Event> {
    open: Option<usize>,
    sections: Vec<(String, Node<Event>)>,
    on_change: Arc<dyn Fn(Option<usize>) -> Event + Send + Sync>,
}

impl<Event> Accordion<Event> {
    /// The section at the index `open` is open, or none. `on_change` receives what the
    /// user wants to be open.
    pub fn new(
        open: Option<usize>,
        on_change: impl Fn(Option<usize>) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            open,
            sections: Vec::new(),
            on_change: Arc::new(on_change),
        }
    }

    #[must_use]
    pub fn section(mut self, title: impl Into<String>, content: impl View<Event>) -> Self {
        self.sections.push((title.into(), content.into()));
        self
    }
}

impl<Event: 'static> From<Accordion<Event>> for Node<Event> {
    fn from(accordion: Accordion<Event>) -> Self {
        let mut node = Self::new(Widget::Accordion);
        node.fill = true;
        let sections = accordion.sections.into_iter().enumerate();
        node.children = sections
            .map(|(index, (title, content))| {
                let mut section = Self::new(Widget::Section {
                    title,
                    open: accordion.open == Some(index),
                });
                let on_change = Arc::clone(&accordion.on_change);
                section.handler = Some(Handler::Toggle(Box::new(move |open| {
                    on_change(open.then_some(index))
                })));
                section.children.push(content);
                section
            })
            .collect();
        node
    }
}

/// The app's top-level sections.
pub struct Tabs<Event> {
    selected: usize,
    children: Vec<Node<Event>>,
    on_select: With<usize, Event>,
}

impl<Event> Tabs<Event> {
    pub fn new(
        selected: usize,
        on_select: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            selected,
            children: Vec::new(),
            on_select: Box::new(on_select),
        }
    }

    #[must_use]
    pub fn tab(
        mut self,
        title: impl Into<String>,
        icon: IconName,
        content: impl View<Event>,
    ) -> Self {
        let mut tab = Node::new(Widget::Tab {
            title: title.into(),
            icon,
            badge: 0,
        });
        tab.children.push(content.into());
        self.children.push(tab);
        self
    }

    /// Shows a number on the tab that was added last, such as how many things are in a
    /// cart. Nothing is shown for 0.
    ///
    /// ```
    /// # use everyrust_ui::prelude::*;
    /// # #[derive(Clone)] enum Event { TabSelected(usize) }
    /// # let tabs: Node<Event> =
    /// Tabs::new(0, Event::TabSelected)
    ///     .tab("Shop", IconName::List, Text::new("Teas"))
    ///     .tab("Cart", IconName::Cart, Text::new("3 packs"))
    ///     .badge(3)
    /// # .into();
    /// ```
    #[must_use]
    pub fn badge(mut self, count: u32) -> Self {
        if let Some(Widget::Tab { badge, .. }) = self.children.last_mut().map(|tab| &mut tab.widget)
        {
            *badge = count;
        }
        self
    }
}

impl<Event> From<Tabs<Event>> for Node<Event> {
    fn from(tabs: Tabs<Event>) -> Self {
        let mut node = Self::new(Widget::Tabs {
            selected: tabs.selected,
        });
        node.handler = Some(Handler::Select(tabs.on_select));
        node.children = tabs.children;
        node
    }
}

/// One screen, with a title and toolbar actions.
pub struct Screen<Event> {
    title: String,
    toolbar: Vec<Node<Event>>,
    search: Option<Node<Event>>,
    content: Node<Event>,
    sheet: Option<Node<Event>>,
    alert: Option<Node<Event>>,
}

impl<Event> Screen<Event> {
    pub fn new(title: impl Into<String>, content: impl View<Event>) -> Self {
        Self {
            title: title.into(),
            toolbar: Vec::new(),
            search: None,
            content: content.into(),
            sheet: None,
            alert: None,
        }
    }

    #[must_use]
    pub fn toolbar(mut self, button: Button<Event>) -> Self
    where
        Event: Clone + Send + Sync + 'static,
    {
        self.toolbar.push(button.into());
        self
    }

    /// Add a search bar that always shows `text`. `on_change` receives the whole new text
    /// on every edit, and an empty one when the user clears it. The app decides what to
    /// show for it.
    ///
    /// `label` says what the user can search for, until there is a text. The platform
    /// decides where the bar is.
    ///
    /// ```
    /// # use everyrust_ui::prelude::*;
    /// # #[derive(Clone)] enum Event { Searched(String) }
    /// # let (text, results) = ("mint", Text::new("Garden mint"));
    /// # let screen =
    /// Screen::new("Teas", results).search("Name or country", text, Event::Searched)
    /// # ;
    /// ```
    #[must_use]
    pub fn search(
        mut self,
        label: impl Into<String>,
        text: impl Into<String>,
        on_change: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Self {
        let mut search = Node::new(Widget::Search {
            label: label.into(),
            value: text.into(),
        });
        search.handler = Some(Handler::Field {
            change: Box::new(on_change),
            choose: None,
        });
        self.search = Some(search);
        self
    }

    /// Show another screen in front of this one, for a short task.
    ///
    /// It is open as long as the app's view has it. The user can close it with a button
    /// or a gesture of the platform, and the app then receives `on_close`.
    #[must_use]
    pub fn sheet(mut self, screen: Self, on_close: Event) -> Self
    where
        Event: Clone + Send + Sync + 'static,
    {
        let mut sheet = Node::new(Widget::Sheet);
        sheet.handler = Some(Handler::Close(Box::new(move || on_close.clone())));
        sheet.children.push(screen.into());
        self.sheet = Some(sheet);
        self
    }

    /// Ask the user something, or tell them, before they can go on.
    #[must_use]
    pub fn alert(mut self, alert: Alert<Event>) -> Self
    where
        Event: Clone + Send + Sync + 'static,
    {
        self.alert = Some(alert.into());
        self
    }
}

impl<Event> From<Screen<Event>> for Node<Event> {
    fn from(screen: Screen<Event>) -> Self {
        let mut node = Self::new(Widget::Screen {
            title: screen.title,
        });
        node.children.push(screen.content);
        node.children.extend(screen.search);
        if !screen.toolbar.is_empty() {
            let mut toolbar = Self::new(Widget::Toolbar);
            toolbar.children = screen.toolbar;
            node.children.push(toolbar);
        }
        node.children.extend(screen.sheet);
        node.children.extend(screen.alert);
        node
    }
}

/// A stack of screens. The app's model decides which screens are on it.
pub struct Navigation<Event> {
    screens: Vec<Node<Event>>,
    on_back: With<usize, Event>,
}

impl<Event> Navigation<Event> {
    /// `on_back` receives how many screens above the root are left after the
    /// user went back. The app then has to remove the others in its next view.
    pub fn new(
        root: Screen<Event>,
        on_back: impl Fn(usize) -> Event + Send + Sync + 'static,
    ) -> Self {
        Self {
            screens: vec![root.into()],
            on_back: Box::new(on_back),
        }
    }

    /// Put a screen on top. `key` identifies what it shows, so that going from
    /// one item to another opens a new screen.
    #[must_use]
    pub fn push(mut self, key: impl Into<String>, screen: Screen<Event>) -> Self {
        self.screens.push(screen.key(key));
        self
    }
}

impl<Event> From<Navigation<Event>> for Node<Event> {
    fn from(navigation: Navigation<Event>) -> Self {
        let mut node = Self::new(Widget::Navigation);
        node.handler = Some(Handler::Back(navigation.on_back));
        node.children = navigation.screens;
        node
    }
}
