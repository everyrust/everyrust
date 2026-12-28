//! A map with markers, as a plugin of Everyrust: `MapKit` on iOS, Google Maps on Android, and a link
//! to a maps website in a browser.
//!
//! The [README](https://github.com/everyrust/everyrust/tree/main/everyrust_maps) says how to add it
//! to an app, and what Android needs from Google.
//!
//! ```
//! # use everyrust_ui::prelude::*;
//! use everyrust_maps::{Coordinate, Map, Marker};
//!
//! enum Event {
//!     MarkerTapped(String),
//! }
//!
//! let shop = Coordinate::new(27.4728, 89.6390);
//! let map = Map::new("Our shop in Thimphu", shop, 800.0).marker(Marker::new("shop", "Tea Shop", shop));
//!
//! // Only to show it:
//! let node: Node<Event> = map.clone().into();
//! // To know which marker the user tapped:
//! let node = map.on_tap(Event::MarkerTapped);
//! ```

#[cfg(target_arch = "wasm32")]
mod web;

use everyrust_ui::{
    Node,
    plugin::{self, NativeView},
};
use serde::{Deserialize, Serialize};

/// A place on Earth, in degrees.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Coordinate {
    latitude: f64,
    longitude: f64,
}

impl Coordinate {
    /// `latitude` is from -90 in the south to 90 in the north, and `longitude` from -180 in the
    /// west to 180 in the east, as a maps app shows them.
    ///
    /// # Panics
    ///
    /// Panics if a number is outside of these.
    #[must_use]
    pub fn new(latitude: f64, longitude: f64) -> Self {
        assert!(
            (-90.0..=90.0).contains(&latitude),
            "a latitude is from -90 to 90"
        );
        assert!(
            (-180.0..=180.0).contains(&longitude),
            "a longitude is from -180 to 180"
        );
        Self {
            latitude,
            longitude,
        }
    }

    #[must_use]
    pub const fn latitude(self) -> f64 {
        self.latitude
    }

    #[must_use]
    pub const fn longitude(self) -> f64 {
        self.longitude
    }
}

/// A pin on the [`Map`], with the platform's own look.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Marker {
    id: String,
    title: String,
    coordinate: Coordinate,
}

impl Marker {
    /// `id` is what [`Map::on_tap`] gives when the user taps it. Make it unique on the map.
    /// `title` is next to the pin, and assistive technology reads it.
    pub fn new(id: impl Into<String>, title: impl Into<String>, coordinate: Coordinate) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            coordinate,
        }
    }
}

/// A map of a place, with markers: `Map::new(label, center, metres).marker(...)`.
///
/// | | iOS | Android | Browser |
/// | --- | --- | --- | --- |
/// | Shows | The `Map` of `MapKit` | Google Maps, with `maps-compose` | A link for each marker, to a maps website |
/// | A tap on a marker | Selects it | Shows its title | Opens the website |
///
/// The user can move and zoom the map. When the center or the distance changes, the map goes
/// there again. Put it in a [`Node`] with `.into()`, or with [`on_tap`](Self::on_tap).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Map {
    label: String,
    center: Coordinate,
    metres: f64,
    markers: Vec<Marker>,
    taps: bool,
    width: u16,
    height: u16,
}

impl Map {
    /// The map shows at least `metres` around `center`, from one side to the other, and from the
    /// top to the bottom. `label` says what the map shows, for assistive technology, and it is the
    /// text of the link in a browser if there is no marker.
    ///
    /// # Panics
    ///
    /// Panics if `metres` is not more than 0.
    pub fn new(label: impl Into<String>, center: Coordinate, metres: f64) -> Self {
        assert!(
            metres > 0.0 && metres.is_finite(),
            "a map shows more than 0 metres"
        );
        Self {
            label: label.into(),
            center,
            metres,
            markers: Vec::new(),
            taps: false,
            width: 16,
            height: 9,
        }
    }

    /// Adds a marker.
    #[must_use]
    pub fn marker(mut self, marker: Marker) -> Self {
        self.markers.push(marker);
        self
    }

    /// The shape of the map, which takes all the free width. The default is `ratio(16, 9)`.
    ///
    /// # Panics
    ///
    /// Panics if a number is 0.
    #[must_use]
    pub const fn ratio(mut self, width: u16, height: u16) -> Self {
        assert!(width > 0 && height > 0, "a map needs a width and a height");
        self.width = width;
        self.height = height;
        self
    }

    /// The map, which sends the id of a [`Marker`] when the user taps it. **A browser sends
    /// nothing,** because its link opens the website.
    pub fn on_tap<Event>(
        mut self,
        on_tap: impl Fn(String) -> Event + Send + Sync + 'static,
    ) -> Node<Event> {
        self.taps = true;
        plugin::node(&self, on_tap)
    }

    /// A link to the place on a maps website, as a browser shows it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn link(&self, place: Coordinate) -> String {
        // About 1000 pixels of a screen, with 256 for the whole Earth at zoom 0.
        let earth = 40_075_016.7 * place.latitude.to_radians().cos();
        let zoom = (4.0 * earth / self.metres).log2().round().clamp(1.0, 19.0);
        let (latitude, longitude) = (place.latitude, place.longitude);
        format!(
            "https://www.openstreetmap.org/?mlat={latitude:.5}&mlon={longitude:.5}#map={zoom}/{latitude:.5}/{longitude:.5}"
        )
    }
}

impl NativeView for Map {
    const NAME: &'static str = "everyrust_maps.map";
    type Event = String;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        document.create_element("div")
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        web::links(self, element);
    }
}

/// A map without taps. It has the name of [`Map`], so the platforms draw it in the same way.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct Shown(Map);

/// No marker event can come, because the platforms send one only if `taps` is true.
#[derive(Serialize, Deserialize)]
enum NoTap {}

impl NativeView for Shown {
    const NAME: &'static str = Map::NAME;
    type Event = NoTap;

    #[cfg(target_arch = "wasm32")]
    fn create(document: &web_sys::Document) -> Result<web_sys::Element, wasm_bindgen::JsValue> {
        Map::create(document)
    }

    #[cfg(target_arch = "wasm32")]
    fn update(&self, element: &web_sys::Element) {
        self.0.update(element);
    }
}

impl<Event> From<Map> for Node<Event> {
    fn from(map: Map) -> Self {
        plugin::node(&Shown(map), |never| match never {})
    }
}

#[cfg(test)]
mod tests {
    use everyrust_ui::Widget;
    use serde_json::{Value, json};

    use super::*;

    fn input(node: &Node<()>) -> Value {
        let Widget::Plugin { name, input, .. } = node.widget() else {
            panic!("a map is a plugin");
        };
        assert_eq!(name, "everyrust_maps.map");
        serde_json::from_str(input).unwrap()
    }

    fn paro() -> Map {
        let paro = Coordinate::new(27.43, 89.41);
        Map::new("Paro", paro, 50_000.0).marker(Marker::new("butter", "Butter tea", paro))
    }

    #[test]
    fn swift_and_kotlin_get_these() {
        let node = paro().ratio(3, 2).on_tap(|_| ());
        let paro = json!({ "latitude": 27.43, "longitude": 89.41 });
        let expected = json!({
            "label": "Paro",
            "center": paro,
            "metres": 50_000.0,
            "markers": [{ "id": "butter", "title": "Butter tea", "coordinate": paro }],
            "taps": true,
            "width": 3,
            "height": 2,
        });
        assert_eq!(input(&node), expected);
    }

    #[test]
    fn a_map_without_taps_says_so() {
        let node: Node<()> = paro().into();
        assert_eq!(input(&node)["taps"], json!(false));
    }

    #[test]
    fn the_link_shows_the_place() {
        let map = paro();
        assert_eq!(
            map.link(map.center),
            "https://www.openstreetmap.org/?mlat=27.43000&mlon=89.41000#map=11/27.43000/89.41000"
        );
        let near = Map::new("Shop", Coordinate::new(0.0, 0.0), 500.0);
        assert!(near.link(near.center).ends_with("#map=18/0.00000/0.00000"));
    }

    #[test]
    #[should_panic(expected = "a latitude is from -90 to 90")]
    fn a_latitude_is_on_earth() {
        let _ = Coordinate::new(91.0, 0.0);
    }
}
