//! What the plugin shows in a browser. There is no map control in HTML, so it is a link for each
//! place, which opens it on a maps website.

use wasm_bindgen::JsValue;
use web_sys::{Document, Element};

use crate::{Coordinate, Map};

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
            let link = link(&document, map, map.center, &map.label)?;
            element.append_child(&link)?;
        }
        [marker] => {
            let link = link(&document, map, marker.coordinate, &marker.title)?;
            element.append_child(&link)?;
        }
        markers => {
            let list = document.create_element("ul")?;
            list.set_attribute("aria-label", &map.label)?;
            for marker in markers {
                let item = document.create_element("li")?;
                let link = link(&document, map, marker.coordinate, &marker.title)?;
                item.append_child(&link)?;
                list.append_child(&item)?;
            }
            element.append_child(&list)?;
        }
    }
    Ok(())
}

fn link(document: &Document, map: &Map, place: Coordinate, text: &str) -> Result<Element, JsValue> {
    let link = document.create_element("a")?;
    link.set_attribute("href", &map.link(place))?;
    link.set_attribute("target", "_blank")?;
    link.set_attribute("rel", "noopener")?;
    link.set_text_content(Some(text));
    Ok(link)
}
