//! `ocr.js` against the JS module run under node: the language table and codes, langFor, defaultLangs, cleanLangs,
//! hasText, ocrScale, mediaBox, ocrMatrix, ocrItems (a line with a baseline and one without, minConf), ocrSummary,
//! ocrState and cleanOcrState (bad entries, a replaced index, a malformed item).

use cc_markup::geom::Affine;
use cc_markup::json::stringify;
use cc_markup::ocr::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_ocr_words() {
    assert_eq!(
        stringify(&ocr_langs()),
        stringify(&want(
            r##"{"en":"eng","ar":"ara","cs":"ces","de":"deu","es":"spa","fr":"fra","hi":"hin","id":"ind","it":"ita","ja":"jpn","ko":"kor","nl":"nld","pl":"pol","pt":"por","ru":"rus","th":"tha","tr":"tur","uk":"ukr","vi":"vie","zh-Hans":"chi_sim","zh-Hant":"chi_tra"}"##
        ))
    );
    assert_eq!(
        OCR_CODES.to_vec(),
        [
            "eng", "ara", "ces", "chi_sim", "chi_tra", "deu", "fra", "hin", "ind", "ita", "jpn", "kor", "nld", "pol", "por", "rus", "spa",
            "tha", "tur", "ukr", "vie"
        ]
    );
    assert_eq!(OCR_DPI, 300.0);
    assert_eq!(lang_for("en"), "eng");
    assert_eq!(lang_for("de-AT"), "deu");
    assert_eq!(lang_for("zh-TW"), "chi_tra");
    assert_eq!(lang_for("zh-HK"), "chi_tra");
    assert_eq!(lang_for("zh-Hant"), "chi_tra");
    assert_eq!(lang_for("zh-Hans"), "chi_sim");
    assert_eq!(lang_for("zh"), "eng");
    assert_eq!(lang_for("pt-BR"), "por");
    assert_eq!(lang_for(""), "eng");
    assert_eq!(lang_for(""), "eng");
    assert_eq!(lang_for("xx"), "eng");
    assert_eq!(lang_for("tr"), "tur");
    assert_eq!(
        default_langs("en").into_iter().map(|s| Value::from(s)).collect::<Vec<_>>(),
        want(r##"["eng"]"##).as_array().cloned().unwrap_or_default()
    );
    assert_eq!(
        default_langs("de").into_iter().map(|s| Value::from(s)).collect::<Vec<_>>(),
        want(r##"["deu","eng"]"##).as_array().cloned().unwrap_or_default()
    );
    assert_eq!(
        default_langs("zh-TW").into_iter().map(|s| Value::from(s)).collect::<Vec<_>>(),
        want(r##"["chi_tra","eng"]"##).as_array().cloned().unwrap_or_default()
    );
    assert_eq!(
        default_langs("xx").into_iter().map(|s| Value::from(s)).collect::<Vec<_>>(),
        want(r##"["eng"]"##).as_array().cloned().unwrap_or_default()
    );
    assert_eq!(stringify(&Value::Array(clean_langs(&want(r##"["eng"]"##)))), stringify(&want(r##"["eng"]"##)));
    assert_eq!(
        stringify(&Value::Array(clean_langs(&want(r##"["deu","eng","deu","xxx","jpn","fra"]"##)))),
        stringify(&want(r##"["deu","eng","jpn"]"##))
    );
    assert_eq!(stringify(&Value::Array(clean_langs(&want(r##"[]"##)))), stringify(&want(r##"["eng"]"##)));
    assert_eq!(stringify(&Value::Array(clean_langs(&want(r##"null"##)))), stringify(&want(r##"["eng"]"##)));
    assert_eq!(stringify(&Value::Array(clean_langs(&want(r##""deu""##)))), stringify(&want(r##"["eng"]"##)));
    assert_eq!(stringify(&Value::Array(clean_langs(&want(r##"["zzz"]"##)))), stringify(&want(r##"["eng"]"##)));
    assert_eq!(has_text(&want(r##"[{"str":"x"}]"##)), true);
    assert_eq!(has_text(&want(r##"[{"str":"   "},{}]"##)), false);
    assert_eq!(has_text(&want(r##"[]"##)), false);
    assert_eq!(has_text(&want(r##"null"##)), false);
    assert_eq!(has_text(&want(r##"[{"str":5}]"##)), true);
    assert_eq!(ocr_scale(612.0, 792.0, 300.0, 6000.0, 36e6), 4.166666666666667);
    assert_eq!(ocr_scale_default(612.0, 792.0), 4.166666666666667);
    assert_eq!(ocr_scale(10000.0, 100.0, 300.0, 6000.0, 36e6), 0.6);
    assert_eq!(ocr_scale_default(10000.0, 100.0), 0.6);
    assert_eq!(ocr_scale(50000.0, 50000.0, 300.0, 6000.0, 36e6), 0.12);
    assert_eq!(ocr_scale_default(50000.0, 50000.0), 0.12);
    assert_eq!(ocr_scale(1.0, 1.0, 200.0, 10.0, 100.0), 2.7777777777777777);
    assert_eq!(ocr_scale(0.0, 0.0, 300.0, 6000.0, 36e6), 4.166666666666667);
    assert_eq!(ocr_scale_default(0.0, 0.0), 4.166666666666667);
    assert_eq!(ocr_scale(4000.0, 3000.0, 300.0, 6000.0, 36e6), 1.5);
    assert_eq!(ocr_scale_default(4000.0, 3000.0), 1.5);
    assert_eq!(
        stringify(&media_box("%PDF-1.4\n1 0 obj\n/MediaBox [0 0 612 792.24]\nendobj".as_bytes())),
        stringify(&want(r##"[612,792.24]"##))
    );
    assert_eq!(stringify(&media_box("no media box here".as_bytes())), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&media_box("/MediaBox[0 0 100 200]".as_bytes())), stringify(&want(r##"[100,200]"##)));
    assert_eq!(stringify(&media_box("".as_bytes())), stringify(&want(r##"null"##)));
    assert_eq!(
        ocr_matrix(&[2.0, 0.0, 0.0, -2.0, 0.0, 1000.0], 1224.0, 1584.0, 612.0, 792.0).to_vec(),
        want(r##"[1,0,0,1,0,-292]"##)
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|v| v.as_f64().unwrap_or(0.0))
            .collect::<Vec<f64>>()
    );
    let blocks = want(
        r##"[{"paragraphs":[{"lines":[{"baseline":{"x0":10,"y0":50,"x1":110,"y1":58},"words":[{"text":"Hello","bbox":{"x0":10,"y0":40,"x1":60,"y1":60},"confidence":95},{"text":" ","bbox":{"x0":60,"y0":40,"x1":65,"y1":60},"confidence":90},{"text":"world","bbox":{"x0":65,"y0":40,"x1":105,"y1":60},"confidence":80}]},{"baseline":null,"words":[{"text":"tab","bbox":{"x0":12,"y0":100,"x1":40,"y1":120}}]}]}]}]"##,
    );
    let vpt: Affine = [2.0, 0.0, 0.0, -2.0, 0.0, 1000.0];
    assert_eq!(
        stringify(&Value::Array(ocr_items(&blocks, &vpt, 0.0))),
        stringify(&want(
            r##"[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(ocr_items(&blocks, &vpt, 85.0))),
        stringify(&want(
            r##"[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":true,"ocr":true,"conf":95},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}]"##
        ))
    );
    let items0 = want(
        r##"[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}]"##,
    );
    assert_eq!(stringify(&ocr_summary(&items0)), stringify(&want(r##"{"words":3,"conf":88}"##)));
    assert_eq!(stringify(&ocr_summary(&want("[]"))), stringify(&want(r##"{"words":0,"conf":null}"##)));
    assert_eq!(
        stringify(&ocr_summary(&want(r##"[{"str":"a","conf":null},{"str":"b","conf":90}]"##))),
        stringify(&want(r##"{"words":2,"conf":90}"##))
    );
    let entries = want(
        r##"[[0,{"index":0,"items":[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}],"pdf":null,"matrix":[1,0,0,1,0,-292],"langs":["eng"],"words":3,"conf":88}],[2,{"index":2,"items":[],"pdf":null,"matrix":null,"langs":["deu","eng"],"words":0,"conf":null}]]"##,
    );
    assert_eq!(
        stringify(&Value::Array(ocr_state(&entries))),
        stringify(&want(
            r##"[{"index":0,"items":[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}],"pdf":null,"matrix":[1,0,0,1,0,-292],"langs":["eng"],"words":3,"conf":88},{"index":2,"items":[],"pdf":null,"matrix":null,"langs":["deu","eng"],"words":0,"conf":null}]"##
        ))
    );
    let list2 = want(
        r##"[{"index":0,"items":[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}],"matrix":[1,0,0,1,0,-292],"langs":["deu","eng"]},{"index":1,"items":[{"str":"ok","transform":[1,0,0,1,0,0],"width":3,"conf":50}],"pdf":"x","matrix":[1,2]},{"index":2,"items":"no"},{"index":-1,"items":[]},{"index":5,"items":[]},{"index":1.5,"items":[]},null,{"index":1,"items":[{"str":5,"transform":[1,0,0,1,0,0],"width":1},{"str":"a","transform":[1,0,0,1,0],"width":1},{"str":"b","transform":[1,0,0,1,0,0],"width":"x"},{"str":"c","transform":[1,0,0,1,0,0],"width":4,"hasEOL":true,"height":7,"conf":60}]}]"##,
    );
    assert_eq!(
        stringify(&Value::Array(clean_ocr_state(&list2, 5.0))),
        stringify(&want(
            r##"[[0,{"items":[{"str":"Hello","transform":[5.537862658534027,-0.44302901268272216,0.44302901268272216,5.537862658534027,5,475],"width":25.079872407968907,"height":5.555555555555555,"hasEOL":false,"ocr":true,"conf":95},{"str":"world","transform":[7.974522228288986,-0.6379617782631279,0.6379617782631279,7.974522228288986,32.5,472.8],"width":20.063897926375127,"height":7.999999999999988,"hasEOL":true,"ocr":true,"conf":80},{"str":"tab","transform":[11.11111111111111,0,0,11.11111111111111,6,440],"width":14,"height":11.11111111111111,"hasEOL":true,"ocr":true,"conf":null}],"pdf":null,"matrix":null,"langs":["deu","eng"],"words":3,"conf":88}],[1,{"items":[{"str":"c","transform":[1,0,0,1,0,0],"width":4,"height":7,"hasEOL":true,"ocr":true,"conf":60}],"pdf":null,"matrix":null,"langs":["eng"],"words":1,"conf":60}]]"##
        ))
    );
    assert!(clean_ocr_state(&Value::Null, 5.0).is_empty());
}

#[test]
fn ocr_language_memory_round_trips() {
    use cc_markup::ocr::{remember_langs, remembered_langs};
    let langs = vec![json!("eng"), json!("tur")];
    let text = remember_langs(&langs);
    assert_eq!(remembered_langs(Some(&text)), Some(langs));
    assert_eq!(remembered_langs(None), None);
    assert_eq!(remembered_langs(Some("not json")), None);
}

#[test]
fn offline_extra_keeps_english_and_the_locale() {
    use cc_markup::ocr::offline_extra;
    let v = offline_extra("tr", "https://x/tessdata");
    assert!(v.iter().any(|s| s.ends_with("/eng.traineddata.gz")));
    assert!(v.iter().any(|s| s.ends_with("/tur.traineddata.gz")));
    assert_eq!(offline_extra("en", "/d"), vec!["/d/eng.traineddata.gz"]);
}
