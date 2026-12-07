#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::wasm_bindgen_test;

const SCORE: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: C5/16 D5/8. E5/2.\n";

#[wasm_bindgen_test]
fn exports_language_version() {
    assert_eq!(breve_wasm::language_version(), "0.4");
}

#[wasm_bindgen_test]
fn transposes() {
    let out = breve_wasm::transpose(SCORE, "+M2", None, Vec::new()).unwrap();
    assert!(
        out.contains("bar 1 key=D meter=4/4\nVn: D5/16 E5/8. F#5/2."),
        "{out}"
    );
    let some = breve_wasm::transpose(SCORE, "+M2", Some("1".into()), vec!["Vn".into()]).unwrap();
    assert!(some.contains("key=C"), "{some}");
}

#[wasm_bindgen_test]
fn quantises_to_json() {
    let out = breve_wasm::quantise(SCORE, "1/4", false, None, Vec::new()).unwrap();
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        value["score"]
            .as_str()
            .unwrap()
            .contains("Vn: C5/4 E5~ E5/2"),
        "{out}"
    );
    assert_eq!(value["dropped"][0]["bar"], 1);
    assert_eq!(value["dropped"][0]["part"], "Vn");
    assert_eq!(
        value["dropped"][0]["what"],
        "D5 dropped, on the onset of C5"
    );
}

#[wasm_bindgen_test]
fn throws_what_is_wrong() {
    assert!(breve_wasm::transpose(SCORE, "M2", None, Vec::new()).is_err());
    assert!(breve_wasm::transpose("bar x", "+M2", None, Vec::new()).is_err());
    assert!(breve_wasm::quantise(SCORE, "1/5", false, None, Vec::new()).is_err());
    assert!(breve_wasm::quantise(SCORE, "1/4", false, None, vec!["Va".into()]).is_err());
}

#[wasm_bindgen_test]
fn scales_to_json() {
    let out = breve_wasm::scale(SCORE, "0.5", None, Vec::new(), None, false).unwrap();
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        value["score"]
            .as_str()
            .unwrap()
            .contains("meter=4/8\nVn: C5/32 D5/16. E5/4."),
        "{out}"
    );
    assert_eq!(value["added"], 0);
    assert!(breve_wasm::scale(SCORE, "5/4", None, Vec::new(), None, false).is_err());
    assert!(breve_wasm::scale(SCORE, "2", None, Vec::new(), Some("3/4".into()), false).is_err());
}

#[wasm_bindgen_test]
fn copies_and_moves_bars() {
    let out = breve_wasm::copy(
        SCORE,
        "1",
        Some("1".into()),
        None,
        Vec::new(),
        Vec::new(),
        Some("+P8".into()),
        None,
    )
    .unwrap();
    assert!(out.contains("bar 2\nVn: C6/16 D6/8. E6/2.\n"), "{out}");
    let moved = breve_wasm::move_bars(
        &out,
        "2",
        Some("0".into()),
        None,
        Vec::new(),
        Vec::new(),
        None,
    )
    .unwrap();
    assert!(
        moved.contains("bar 1 key=C meter=4/4\nVn: C6/16"),
        "{moved}"
    );
    assert!(breve_wasm::copy(SCORE, "1", None, None, Vec::new(), Vec::new(), None, None).is_err());
}
