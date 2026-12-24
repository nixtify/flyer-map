//! Reading QR codes from the camera on the background thread (`fm-derive` in a Web Worker): a picture takes an old phone longer than the
//! screen may wait. The first call loads the thread.
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/derive.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch, js_name = codes)]
    async fn codes_there(rgba: js_sys::Uint8Array, width: u32) -> Result<JsValue, JsValue>;
}

/// Is there a camera to ask for, and a thread to read its pictures?
pub fn available() -> bool {
    supported() && crate::platform::camera::available()
}

/// The texts of the QR codes in a picture. `Err`: the thread does not run.
pub async fn codes(rgba: js_sys::Uint8Array, width: u32) -> Result<Vec<String>, ()> {
    let started = crate::diag::now();
    let Ok(found) = codes_there(rgba, width).await else {
        fm_diag::count("scan.failed", 1);
        return Err(());
    };
    // how long, never what: a code opens a door
    fm_diag::observe("scan.read_ms", crate::diag::now() - started);
    Ok(js_sys::Array::from(&found).iter().filter_map(|text| text.as_string()).collect())
}
