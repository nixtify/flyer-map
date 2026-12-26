//! The camera, for reading a QR code. Its pictures stay on the device: they go to the background thread and nowhere else.
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, MediaDevices, MediaStream, MediaStreamTrack, MediaStreamTrackState};

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The person, or the device, does not allow it.
    Denied,
    /// No camera here, or another app holds it.
    Missing,
}

/// The one behind if there are two; sharp enough for a code across a table, small enough for an old phone.
const WANTED: &str = r#"{"audio":false,"video":{"facingMode":{"ideal":"environment"},"width":{"ideal":1280},"height":{"ideal":720}}}"#;

/// How many pixels wide and high the pictures for reading are at most.
const PICTURE: u32 = 600;

/// A camera that is on. It goes off when this is dropped.
pub struct Camera {
    stream: MediaStream,
    video: HtmlVideoElement,
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

/// `None` in a browser without cameras for pages, or on a page without https.
fn devices() -> Option<MediaDevices> {
    let navigator = web_sys::window()?.navigator();
    js_sys::Reflect::get(&navigator, &"mediaDevices".into()).ok()?.dyn_into().ok()
}

pub fn available() -> bool {
    devices().is_some()
}

fn off(stream: &MediaStream) {
    for track in stream.get_tracks() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

impl Camera {
    /// Switch the camera on (the browser asks the person the first time) and show what it sees in `video`.
    pub async fn open(video: HtmlVideoElement) -> Result<Camera, Refused> {
        let devices = devices().ok_or(Refused::Missing)?;
        let wanted = js_sys::JSON::parse(WANTED).map_err(|_| Refused::Missing)?;
        let asked = devices.get_user_media_with_constraints(wanted.unchecked_ref()).map_err(|_| Refused::Missing)?;
        let stream: MediaStream = JsFuture::from(asked).await.map_err(refused)?.unchecked_into();
        let Some((canvas, context)) = paper() else {
            off(&stream);
            return Err(Refused::Missing);
        };
        // from here on dropping it switches the camera off
        let camera = Camera { stream, video, canvas, context };
        camera.video.set_src_object(Some(&camera.stream));
        // the element plays by itself (`autoplay`); a browser that saves power wants to be asked
        if let Ok(playing) = camera.video.play() {
            let _ = JsFuture::from(playing).await;
        }
        Ok(camera)
    }

    /// The device took it away: unplugged, or its permission withdrawn.
    pub fn lost(&self) -> bool {
        self.stream.get_tracks().iter().all(|track| track.unchecked_into::<MediaStreamTrack>().ready_state() == MediaStreamTrackState::Ended)
    }

    /// The middle of what the camera sees now, a square: its pixels (RGBA) and its width. `None` while there is no picture yet.
    pub fn picture(&self) -> Option<(js_sys::Uint8Array, u32)> {
        let (width, height) = (self.video.video_width(), self.video.video_height());
        let from = width.min(height);
        if from == 0 {
            return None;
        }
        let side = from.min(PICTURE);
        if self.canvas.width() != side {
            self.canvas.set_width(side);
            self.canvas.set_height(side);
        }
        let (x, y, from, to) = (f64::from(width - from) / 2.0, f64::from(height - from) / 2.0, f64::from(from), f64::from(side));
        self.context.draw_image_with_html_video_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(&self.video, x, y, from, from, 0.0, 0.0, to, to).ok()?;
        let image = self.context.get_image_data(0.0, 0.0, to, to).ok()?;
        // the bytes stay outside of the app's memory: they only pass through to the background thread
        let bytes = js_sys::Reflect::get(&image, &"data".into()).ok()?;
        Some((js_sys::Uint8Array::new(&bytes), side))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        off(&self.stream);
        self.video.set_src_object(None);
    }
}

fn refused(error: JsValue) -> Refused {
    match error.dyn_ref::<web_sys::DomException>().map(|e| e.name()).as_deref() {
        Some("NotAllowedError") => Refused::Denied,
        _ => Refused::Missing,
    }
}

/// A canvas that is not shown, to take the pixels from.
fn paper() -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let canvas: HtmlCanvasElement = web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    // its pixels are read every time: kept in memory, not on the graphics card
    let often = js_sys::Object::new();
    js_sys::Reflect::set(&often, &"willReadFrequently".into(), &true.into()).ok()?;
    let context = canvas.get_context_with_context_options("2d", &often).ok()??.dyn_into().ok()?;
    Some((canvas, context))
}
