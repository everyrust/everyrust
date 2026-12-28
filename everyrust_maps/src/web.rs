//! What the plugin shows in a browser. There is no map control in HTML, so it is a link for each
//! place, which opens it in Google Maps.

use everyrust_ui::plugin;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Document, Element};

use crate::{Coordinate, Map, Marker};

pub fn links(map: &Map, element: &Element) {
    if let Err(error) = draw(map, element) {
        web_sys::console::error_2(&"everyrust_maps.map can't be drawn".into(), &error);
    }
}

fn draw(map: &Map, element: &Element) -> Result<(), JsValue> {
    let document = element
        .owner_document()
        .ok_or_else(|| JsValue::from_str("the map is in no page"))?;
    element.set_inner_html("");
    match map.markers.as_slice() {
        [] => {
            let link = link(&document, map.center, &map.label)?;
            element.append_child(&link)?;
        }
        [marker] => {
            let link = marker_link(&document, map, marker, element)?;
            element.append_child(&link)?;
        }
        markers => {
            let list = document.create_element("ul")?;
            list.set_attribute("aria-label", &map.label)?;
            for marker in markers {
                let item = document.create_element("li")?;
                let link = marker_link(&document, map, marker, element)?;
                item.append_child(&link)?;
                list.append_child(&item)?;
            }
            element.append_child(&list)?;
        }
    }
    Ok(())
}

/// The link of a marker. With `taps`, a click also sends its id from the `map` element, and the
/// browser still opens the link.
fn marker_link(
    document: &Document,
    map: &Map,
    marker: &Marker,
    element: &Element,
) -> Result<Element, JsValue> {
    let link = link(document, marker.coordinate, &marker.title)?;
    if map.taps {
        let (element, id) = (element.clone(), marker.id.clone());
        let clicked = Closure::<dyn Fn()>::new(move || plugin::send::<Map>(&element, &id));
        link.add_event_listener_with_callback("click", clicked.as_ref().unchecked_ref())?;
        // The browser frees it together with the link.
        clicked.into_js_value();
    }
    Ok(link)
}

fn link(document: &Document, place: Coordinate, text: &str) -> Result<Element, JsValue> {
    let link = document.create_element("a")?;
    link.set_attribute("href", &Map::link(place))?;
    link.set_attribute("target", "_blank")?;
    link.set_attribute("rel", "noopener")?;
    link.set_text_content(Some(text));
    Ok(link)
}
