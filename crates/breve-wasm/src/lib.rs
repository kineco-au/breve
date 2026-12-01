//! WebAssembly bindings for the Breve library.

use wasm_bindgen::prelude::*;

/// The version of the Breve language the library implements.
#[wasm_bindgen(js_name = languageVersion)]
pub fn language_version() -> String {
    breve::language_version().to_owned()
}
