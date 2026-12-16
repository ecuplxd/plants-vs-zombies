use js_sys::Math;
use wasm_bindgen::prelude::*;
use wasm_bindgen::{prelude::Closure, JsCast};

pub fn window() -> web_sys::Window {
    web_sys::window().expect("no global `window` exists")
}

pub fn request_animation_frame(f: &Closure<dyn FnMut()>) {
    window()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .expect("should register `requestAnimationFrame` OK");
}

#[wasm_bindgen]
pub fn init() {
    console_error_panic_hook::set_once();
}

pub fn get_random_int(min: f64, max: f64) -> f64 {
    let min = Math::ceil(min);
    let max = Math::floor(max);

    return Math::floor(Math::random() * (max - min)) + min;
}

pub fn from_js_json<T>(json: &JsValue) -> T
where
    T: for<'de> serde::Deserialize<'de>,
{
    let text = js_sys::JSON::stringify(json).expect("json stringify failed");
    let text = text.as_string().expect("json to string failed");

    serde_json::from_str(&text).expect("json parse failed")
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => {
        web_sys::console::log_1(&format!($($t)*).into())
    }
}

#[macro_export]
macro_rules! asset_json {
    ($name: tt) => {
        concat!("main/assets/jsons/", $name, ".json")
    };
}

#[macro_export]
macro_rules! asset_image {
    ($name: tt) => {
        (concat!("main/assets/images/", $name), ".png")
    };
    ($name: tt, $ext: tt) => {
        (concat!("main/assets/images/", $name), concat!(".", $ext))
    };
}
