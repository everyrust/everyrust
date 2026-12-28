//! What the plugin does in a browser.

use std::time::Duration;

use everyrust_ui::plugin::{Bytes, PluginError};
use js_sys::{Array, Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, Document, File, HtmlCanvasElement, HtmlInputElement,
    HtmlVideoElement, ImageBitmap, Response, Url, Window,
};

use crate::{Media, Photo, PickMedia, PickPhotos, PickVideos, ReadPhoto, TakePhoto, VideoFile};

fn window() -> Window {
    web_sys::window().expect("the UI runs in a page")
}

fn document() -> Document {
    window().document().expect("a window has a page")
}

pub async fn pick(pick: PickPhotos) -> Result<Vec<Photo>, PluginError> {
    let mut photos = Vec::new();
    for file in choose("image/*", pick.max, false).await? {
        photos.push(copy(&file, pick.side).await?);
    }
    Ok(photos)
}

pub async fn pick_videos(pick: PickVideos) -> Result<Vec<VideoFile>, PluginError> {
    let mut videos = Vec::new();
    for file in choose("video/*", pick.max, false).await? {
        match video(&file).await {
            Ok(video) => videos.push(video),
            Err(error) => {
                // The app gets none of them, so nothing else frees them.
                for video in &videos {
                    free(&video.url);
                }
                return Err(error);
            }
        }
    }
    Ok(videos)
}

pub async fn pick_media(pick: PickMedia) -> Result<Vec<Media>, PluginError> {
    let mut media = Vec::new();
    for file in choose("image/*,video/*", pick.max, false).await? {
        let one = if file.type_().starts_with("video/") {
            video(&file).await.map(Media::Video)
        } else {
            copy(&file, pick.side).await.map(Media::Photo)
        };
        match one {
            Ok(one) => media.push(one),
            Err(error) => {
                for one in &media {
                    free(match one {
                        Media::Photo(photo) => &photo.url,
                        Media::Video(video) => &video.url,
                    });
                }
                return Err(error);
            }
        }
    }
    Ok(media)
}

fn free(url: &str) {
    let _ = Url::revoke_object_url(url);
}

pub async fn take(take: TakePhoto) -> Result<Option<Photo>, PluginError> {
    match choose("image/*", 1, true).await?.first() {
        Some(file) => copy(file, take.side).await.map(Some),
        None => Ok(None),
    }
}

/// The files that the user chooses. A phone shows its photos for this, or opens its camera.
async fn choose(accept: &str, max: u16, camera: bool) -> Result<Vec<File>, JsValue> {
    let input: HtmlInputElement = document().create_element("input")?.unchecked_into();
    input.set_type("file");
    input.set_accept(accept);
    input.set_multiple(max > 1);
    if camera {
        // The one on the back. The user can turn it. A browser on a computer ignores this.
        input.set_attribute("capture", "environment")?;
    }
    let closed = Promise::new(&mut |done, _| {
        let done = Closure::once_into_js(move || done.call0(&JsValue::NULL));
        for event in ["change", "cancel"] {
            let _ = input.add_event_listener_with_callback(event, done.unchecked_ref());
        }
    });
    input.click();
    JsFuture::from(closed).await?;
    let files = input.files().map_or_else(Array::new, |f| Array::from(&f));
    // The browser can't stop the user from choosing more.
    let files = files.iter().take(max.into()).map(JsCast::unchecked_into);
    Ok(files.collect())
}

/// The file itself, which the browser keeps as it is now, so it needs no copy.
///
/// Its URL lives as long as the page, because the app decides how long it shows the video.
async fn video(file: &File) -> Result<VideoFile, PluginError> {
    let player: HtmlVideoElement = document().create_element("video")?.unchecked_into();
    player.set_preload("metadata");
    // Its own URL, which is freed right after, whatever happens.
    let probe = Probe(Url::create_object_url_with_blob(file)?);
    let mut handlers = None;
    let read = Promise::new(&mut |done, _| {
        // One for each, because both can come. A second answer does nothing.
        let answer = move || {
            let _ = done.call0(&JsValue::NULL);
        };
        let loaded = Closure::<dyn FnMut()>::new(answer.clone());
        let failed = Closure::<dyn FnMut()>::new(answer);
        player.set_onloadedmetadata(Some(loaded.as_ref().unchecked_ref()));
        player.set_onerror(Some(failed.as_ref().unchecked_ref()));
        handlers = Some((loaded, failed));
    });
    player.set_src(&probe.0);
    JsFuture::from(read).await?;
    player.set_onloadedmetadata(None);
    player.set_onerror(None);
    drop(handlers);
    // All are 0 if the browser can't play it, such as HEVC in Firefox.
    let length = |pixels: u32| u16::try_from(pixels).unwrap_or(u16::MAX);
    let seconds = Some(player.duration()).filter(|seconds| seconds.is_finite() && *seconds > 0.0);
    let duration = seconds.map_or(Duration::ZERO, Duration::from_secs_f64);
    let (width, height) = (length(player.video_width()), length(player.video_height()));
    player.remove_attribute("src")?;
    player.load();
    drop(probe);
    // The size of a `File` is a whole number, kept in a JavaScript number.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bytes = file.size() as u64;
    Ok(VideoFile::new(
        Url::create_object_url_with_blob(file)?,
        width,
        height,
        duration,
        bytes,
    ))
}

/// A URL that is freed when it is dropped.
struct Probe(String);

impl Drop for Probe {
    fn drop(&mut self) {
        free(&self.0);
    }
}

/// An upright and smaller copy as a JPEG file.
async fn copy(file: &Blob, side: u16) -> Result<Photo, PluginError> {
    let image = window().create_image_bitmap_with_blob(file)?;
    let image = JsFuture::from(image)
        .await
        .map_err(|_| PluginError::Failed("the browser can't read this photo".into()))?;
    let image: ImageBitmap = image.unchecked_into();
    let (width, height) = fit(image.width(), image.height(), side);

    let canvas: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
    canvas.set_width(width.into());
    canvas.set_height(height.into());
    let context = canvas.get_context("2d")?;
    let context = context.ok_or_else(|| PluginError::Failed("the photo is too large".into()))?;
    let context: CanvasRenderingContext2d = context.unchecked_into();
    let (w, h) = (f64::from(width), f64::from(height));
    // A JPEG file has nothing that you can see through.
    context.set_fill_style_str("white");
    context.fill_rect(0.0, 0.0, w, h);
    context.draw_image_with_image_bitmap_and_dw_and_dh(&image, 0.0, 0.0, w, h)?;
    image.close();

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
