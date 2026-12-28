//! What the plugin does in a browser: `<audio>` plays, and `MediaRecorder` records.

// A browser has one thread.
#![allow(clippy::future_not_send)]

use std::{cell::RefCell, rc::Rc};

use everyrust_ui::plugin::{Bytes, PluginError};
use js_sys::{Array, Promise, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, Document, DomException, Element, HtmlAudioElement,
    MediaRecorder, MediaRecorderOptions, MediaStream, MediaStreamConstraints, MediaStreamTrack,
    RecordingState, Response, Url, Window,
};

use crate::{PlaySound, ReadRecording, Recording, SoundPlayer};

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

pub fn create_player(document: &Document) -> Result<Element, JsValue> {
    let audio = document.create_element("audio")?;
    audio.set_attribute("controls", "")?;
    // The length, and not the whole file.
    audio.set_attribute("preload", "metadata")?;
    audio.set_attribute("style", "display: block; width: 100%")?;
    Ok(audio)
}

pub fn update_player(player: &SoundPlayer, element: &Element) {
    if element.get_attribute("src").as_deref() != Some(&player.url) {
        let _ = element.set_attribute("src", &player.url);
    }
    let _ = element.set_attribute("aria-label", &player.title);
}

/// A URL of the page's own, which is freed when it is dropped.
struct Owned(String);

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = Url::revoke_object_url(&self.0);
    }
}

pub async fn play(sound: PlaySound) -> Result<(), PluginError> {
    let owned = match &sound.bytes {
        Some(Bytes(bytes)) => {
            let parts = Array::of1(&Uint8Array::from(bytes.as_slice()));
            let blob = Blob::new_with_u8_array_sequence(&parts)?;
            Some(Owned(Url::create_object_url_with_blob(&blob)?))
        }
        None => None,
    };
    let url = match (&owned, &sound.url) {
        (Some(owned), _) => owned.0.clone(),
        (None, Some(url)) => url.clone(),
        (None, None) => return Err(PluginError::Failed("there is no sound".into())),
    };
    let audio = HtmlAudioElement::new_with_src(&url)?;
    let ended = Promise::new(&mut |done, failed| {
        let done = Closure::once_into_js(move || done.call0(&JsValue::NULL));
        let failed = Closure::once_into_js(move || failed.call0(&JsValue::NULL));
        audio.set_onended(Some(done.unchecked_ref()));
        audio.set_onerror(Some(failed.unchecked_ref()));
    });
    // It fails if the user didn't press anything on the page yet.
    JsFuture::from(audio.play()?).await?;
    let played = JsFuture::from(ended).await;
    audio.set_onended(None);
    audio.set_onerror(None);
    drop(owned);
    played
        .map(drop)
        .map_err(|_| PluginError::Failed("this sound can't be played".into()))
}

/// What records, until it stops.
struct Active {
    recorder: MediaRecorder,
    stream: MediaStream,
    parts: Rc<RefCell<Vec<Blob>>>,
    /// In milliseconds.
    started: f64,
    _on_data: Closure<dyn FnMut(BlobEvent)>,
}

thread_local! {
    static RECORDING: RefCell<Option<Active>> = const { RefCell::new(None) };
}

fn is_recording() -> bool {
    RECORDING.with(|recording| recording.borrow().is_some())
}

/// The types to ask for, in this order: M4A as on iOS and Android, and then what Firefox has.
const TYPES: [&str; 3] = [
    "audio/mp4",
    "audio/webm;codecs=opus",
    "audio/ogg;codecs=opus",
];

pub async fn record() -> Result<(), PluginError> {
    if is_recording() {
        return Err(PluginError::Failed("it records already".into()));
    }
    let navigator = window().navigator();
    // Both are missing on a page without `https`, and `MediaRecorder` in old browsers.
    let devices = Reflect::get(&navigator, &"mediaDevices".into())?;
    let recorders = Reflect::get(&js_sys::global(), &"MediaRecorder".into())?;
    if devices.is_undefined() || recorders.is_undefined() {
        return Err(PluginError::Unavailable);
    }
    let devices: web_sys::MediaDevices = devices.unchecked_into();
    let wanted = MediaStreamConstraints::new();
    wanted.set_audio(&JsValue::TRUE);
    // The browser asks the user, if it didn't before.
    let stream = JsFuture::from(devices.get_user_media_with_constraints(&wanted)?)
        .await
        .map_err(refused)?;
    let stream: MediaStream = stream.unchecked_into();
    // Another call could have started while the user was asked.
    if is_recording() {
        stop_tracks(&stream);
        return Err(PluginError::Failed("it records already".into()));
    }
    let options = MediaRecorderOptions::new();
    if let Some(kind) = TYPES
        .into_iter()
        .find(|kind| MediaRecorder::is_type_supported(kind))
    {
        options.set_mime_type(kind);
    }
    let recorder =
        match MediaRecorder::new_with_media_stream_and_media_recorder_options(&stream, &options) {
            Ok(recorder) => recorder,
            Err(error) => {
                stop_tracks(&stream);
                return Err(error.into());
            }
        };
    let parts = Rc::new(RefCell::new(Vec::new()));
    let on_data = {
        let parts = Rc::clone(&parts);
        Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
            if let Some(part) = event.data() {
                parts.borrow_mut().push(part);
            }
        })
    };
    recorder.set_ondataavailable(Some(on_data.as_ref().unchecked_ref()));
    if let Err(error) = recorder.start() {
        stop_tracks(&stream);
        return Err(error.into());
    }
    let active = Active {
        recorder,
        stream,
        parts,
        started: js_sys::Date::now(),
        _on_data: on_data,
    };
    RECORDING.with(|recording| *recording.borrow_mut() = Some(active));
    Ok(())
}

/// The user said no, or there is no microphone.
fn refused(error: JsValue) -> PluginError {
    match error
        .dyn_ref::<DomException>()
        .map(DomException::name)
        .as_deref()
    {
        Some("NotAllowedError" | "SecurityError") => PluginError::Denied,
        Some("NotFoundError" | "OverconstrainedError") => PluginError::Unavailable,
        _ => error.into(),
    }
}

/// Turns the microphone off, so the browser doesn't show it any more.
fn stop_tracks(stream: &MediaStream) {
    for track in stream.get_tracks() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

pub async fn stop() -> Result<Option<Recording>, PluginError> {
    let Some(active) = RECORDING.with(|recording| recording.borrow_mut().take()) else {
        return Ok(None);
    };
    let recorder = &active.recorder;
    if recorder.state() != RecordingState::Inactive {
        // The last part comes before this.
        let stopped = Promise::new(&mut |done, _| {
            let done = Closure::once_into_js(move || done.call0(&JsValue::NULL));
            recorder.set_onstop(Some(done.unchecked_ref()));
        });
        let asked = recorder.stop();
        if asked.is_ok() {
            JsFuture::from(stopped).await?;
        }
        recorder.set_onstop(None);
    }
    recorder.set_ondataavailable(None);
    stop_tracks(&active.stream);
    let seconds = (js_sys::Date::now() - active.started).max(0.0);
    // What the browser chose, such as `audio/webm;codecs=opus`, without the codec.
    let full = recorder.mime_type();
    let kind = full.split(';').next().unwrap_or_default().trim().to_owned();
    let parts: Array = active.parts.borrow().iter().collect();
    let options = BlobPropertyBag::new();
    options.set_type(&full);
    let blob = Blob::new_with_blob_sequence_and_options(&parts, &options)?;
    // A length is a whole number, kept in a JavaScript number.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (duration, size) = (seconds as u64, blob.size() as u64);
    Ok(Some(Recording {
        url: Url::create_object_url_with_blob(&blob)?,
        duration,
        size,
        kind: if kind.is_empty() {
            "audio/webm".into()
        } else {
            kind
        },
    }))
}

pub async fn read(recording: ReadRecording) -> Result<Bytes, PluginError> {
    let file = JsFuture::from(window().fetch_with_str(&recording.url)).await?;
    let bytes = JsFuture::from(file.unchecked_into::<Response>().array_buffer()?).await?;
    Ok(Bytes(Uint8Array::new(&bytes).to_vec()))
}
