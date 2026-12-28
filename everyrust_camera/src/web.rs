//! What the plugin does in a browser: a plain `<video>`, without controls, which shows the stream
//! of `getUserMedia`.
//!
//! The element keeps what it needs in attributes, so a photo can find it: `data-facing` is the
//! camera that it wants, and `data-state` one of the states below.

// A browser has one thread.
#![allow(clippy::future_not_send)]

use everyrust_ui::plugin::{self, Bytes, PluginError};
use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Blob, CanvasRenderingContext2d, Document, DomException, Element, HtmlCanvasElement,
    HtmlVideoElement, MediaStream, MediaStreamConstraints, MediaStreamTrack, MutationObserver,
    MutationObserverInit, Response, Url, VisibilityState, Window,
};

use crate::{Camera, CameraEvent, Capture, Facing, Photo, ReadPhoto};

const CAMERA: &str = "data-everyrust-camera";
const FACING: &str = "data-facing";
const STATE: &str = "data-state";
/// The browser asks the user, or looks for the camera.
const STARTING: &str = "starting";
const STARTED: &str = "started";
const DENIED: &str = "denied";
const UNAVAILABLE: &str = "unavailable";
/// The page is hidden, so the camera is off until it comes back.
const OFF: &str = "off";

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

pub fn create(document: &Document) -> Result<Element, JsValue> {
    let video: HtmlVideoElement = document.create_element("video")?.unchecked_into();
    video.set_attribute(CAMERA, "")?;
    // Plays by itself, in its place on a phone, and without sound, which it has none of.
    video.set_autoplay(true);
    video.set_muted(true);
    video.set_attribute("playsinline", "")?;
    // A live picture, and not a video with a time, for a screen reader.
    video.set_attribute("role", "img")?;
    video.set_attribute("style", "display: block; width: 100%; object-fit: cover")?;
    Ok(video.into())
}

pub fn update(camera: &Camera, element: &Element) {
    let video: &HtmlVideoElement = element.unchecked_ref();
    let _ = video.set_attribute("aria-label", &camera.label);
    let shape = format!("{} / {}", camera.width, camera.height);
    let _ = video.style().set_property("aspect-ratio", &shape);
    let facing = facing_mode(camera.facing);
    if video.get_attribute(FACING).is_none() {
        watch(video);
    }
    if video.get_attribute(FACING).as_deref() != Some(facing) {
        let _ = video.set_attribute(FACING, facing);
        start(video);
    }
}

/// The names of `getUserMedia`.
const fn facing_mode(facing: Facing) -> &'static str {
    match facing {
        Facing::Back => "environment",
        Facing::Front => "user",
    }
}

/// Turns the camera off when the element leaves the page, and while the page is hidden, such as in
/// another tab.
fn watch(video: &HtmlVideoElement) {
    let document = window().document().expect("a window has a page");
    let shown = video.clone();
    let visibility = Closure::<dyn Fn()>::new(move || {
        let document = window().document().expect("a window has a page");
        let state = shown.get_attribute(STATE);
        if document.visibility_state() == VisibilityState::Hidden {
            if state.as_deref() == Some(STARTED) {
                stop(&shown);
                let _ = shown.set_attribute(STATE, OFF);
            }
        } else if state.as_deref() == Some(OFF) && shown.is_connected() {
            start(&shown);
        }
    })
    .into_js_value();
    let _ =
        document.add_event_listener_with_callback("visibilitychange", visibility.unchecked_ref());

    let watched = video.clone();
    let mut was_connected = false;
    let changed =
        Closure::<dyn FnMut(Array, MutationObserver)>::new(move |_, observer: MutationObserver| {
            if watched.is_connected() {
                was_connected = true;
            } else if was_connected {
                stop(&watched);
                let _ = watched.set_attribute(STATE, OFF);
                observer.disconnect();
                let document = window().document().expect("a window has a page");
                let _ = document.remove_event_listener_with_callback(
                    "visibilitychange",
                    visibility.unchecked_ref(),
                );
            }
        })
        .into_js_value();
    if let Ok(observer) = MutationObserver::new(changed.unchecked_ref()) {
        let options = MutationObserverInit::new();
        options.set_child_list(true);
        options.set_subtree(true);
        let _ = observer.observe_with_options(&document, &options);
    }
}

/// Asks for the camera of `data-facing`, and shows it.
fn start(video: &HtmlVideoElement) {
    stop(video);
    let _ = video.set_attribute(STATE, STARTING);
    let video = video.clone();
    spawn_local(async move {
        let wanted = video.get_attribute(FACING).unwrap_or_default();
        let outcome = open(&wanted).await;
        // The app wants the other camera now, and another start shows it.
        let is_old = video.get_attribute(FACING).as_deref() != Some(wanted.as_str());
        let is_hidden =
            window().document().map(|d| d.visibility_state()) == Some(VisibilityState::Hidden);
        match outcome {
            Ok(stream) if is_old || !video.is_connected() || is_hidden => {
                stop_stream(&stream);
                if !is_old {
                    let _ = video.set_attribute(STATE, OFF);
                }
            }
            Ok(stream) => {
                video.set_src_object(Some(&stream));
                let _ = video.set_attribute(STATE, STARTED);
                // `autoplay` does it too. A browser can still refuse, and then shows nothing.
                if let Ok(playing) = video.play() {
                    let _ = JsFuture::from(playing).await;
                }
                plugin::send::<Camera>(&video, &CameraEvent::Started);
            }
            Err(_) if is_old => {}
            Err(event) => {
                let state = match event {
                    CameraEvent::Denied => DENIED,
                    _ => UNAVAILABLE,
                };
                let _ = video.set_attribute(STATE, state);
                plugin::send::<Camera>(&video, &event);
            }
        }
    });
}

/// The stream of the camera that faces `facing_mode`, or why there is none.
async fn open(facing_mode: &str) -> Result<MediaStream, CameraEvent> {
    // There is none outside of HTTPS and `localhost`.
    let devices = window().navigator().media_devices();
    let devices = devices.map_err(|_| CameraEvent::Unavailable)?;
    let video = Object::new();
    // `ideal`, so that a computer with one camera shows it for both.
    let _ = Reflect::set(&video, &"facingMode".into(), &facing_mode.into());
    let constraints = MediaStreamConstraints::new();
    constraints.set_video(&video);
    constraints.set_audio(&false.into());
    let asked = devices.get_user_media_with_constraints(&constraints);
    let asked = asked.map_err(|_| CameraEvent::Unavailable)?;
    match JsFuture::from(asked).await {
        Ok(stream) => Ok(stream.unchecked_into()),
        Err(error) => {
            let name = error.dyn_ref::<DomException>().map(DomException::name);
            Err(match name.as_deref() {
                // The second one is a page that may not use the camera, such as in a frame.
                Some("NotAllowedError" | "SecurityError") => CameraEvent::Denied,
                // No camera, or another app has it.
                _ => CameraEvent::Unavailable,
            })
        }
    }
}

fn stop(video: &HtmlVideoElement) {
    if let Some(stream) = video.src_object() {
        if let Some(stream) = stream.dyn_ref::<MediaStream>() {
            stop_stream(stream);
        }
        video.set_src_object(None);
    }
}

fn stop_stream(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

pub async fn capture(capture: Capture) -> Result<Photo, PluginError> {
    let document = window().document().expect("a window has a page");
    let started = format!("video[{CAMERA}][{STATE}=\"{STARTED}\"]");
    let Some(video) = document.query_selector(&started)? else {
        let denied = format!("video[{CAMERA}][{STATE}=\"{DENIED}\"]");
        if document.query_selector(&denied)?.is_some() {
            return Err(PluginError::Denied);
        }
        return Err(PluginError::Failed("no camera is on the screen".into()));
    };
    let video: HtmlVideoElement = video.unchecked_into();
    let (width, height) = fit(video.video_width(), video.video_height(), capture.side);

    let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    canvas.set_width(width.into());
    canvas.set_height(height.into());
    let context = canvas.get_context("2d")?;
    let context = context.ok_or_else(|| PluginError::Failed("the photo is too large".into()))?;
    let context: CanvasRenderingContext2d = context.unchecked_into();
    let (w, h) = (f64::from(width), f64::from(height));
    context.draw_image_with_html_video_element_and_dw_and_dh(&video, 0.0, 0.0, w, h)?;

    let mut failed = None;
    let blob = Promise::new(&mut |done, _| {
        let quality = JsValue::from_f64(0.85);
        failed = canvas
            .to_blob_with_type_and_encoder_options(&done, "image/jpeg", &quality)
            .err();
    });
    if let Some(error) = failed {
        return Err(error.into());
    }
    let blob = JsFuture::from(blob).await?.dyn_into::<Blob>()?;
    Ok(Photo::new(
        Url::create_object_url_with_blob(&blob)?,
        width,
        height,
    ))
}

/// The size with the same shape, and no side longer than `side`.
fn fit(width: u32, height: u32, side: u16) -> (u16, u16) {
    let longer = width.max(height).max(1);
    let side = u32::from(side).min(longer);
    let scale = |length: u32| {
        let length = (u64::from(length) * u64::from(side) / u64::from(longer)).max(1);
        u16::try_from(length).unwrap_or(u16::MAX)
    };
    (scale(width), scale(height))
}

pub async fn read(photo: ReadPhoto) -> Result<Bytes, PluginError> {
    let file = JsFuture::from(window().fetch_with_str(&photo.url)).await?;
    let bytes = JsFuture::from(file.unchecked_into::<Response>().array_buffer()?).await?;
    Ok(Bytes(Uint8Array::new(&bytes).to_vec()))
}
