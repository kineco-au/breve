#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn exports_language_version() {
    assert_eq!(breve_wasm::language_version(), "0.1");
}
