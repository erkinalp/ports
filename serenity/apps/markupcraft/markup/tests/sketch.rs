//! `stroke-clean.js` (sketch.js) against the JS module run under node: cleanStroke on a line, a tilted line (squared and
//! not), a vertical line, a circle, an arc, a rectangle, a polyline, the degenerate strokes; fitCircle; cleanSketch
//! joining two strokes and to the drawing's own corners.

use cc_markup::json::stringify;
use cc_markup::sketch::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_sketch_cleaning() {
    let inp = want(
        r##"{"line1":[{"x":0,"y":10},{"x":10,"y":10.2},{"x":50,"y":9.9},{"x":100,"y":10}],"tilt":[{"x":0,"y":0},{"x":25,"y":0.8},{"x":50,"y":1.5},{"x":75,"y":2.2},{"x":100,"y":3}],"vert":[{"x":50,"y":0},{"x":50.1,"y":25},{"x":50.2,"y":50},{"x":50.3,"y":75},{"x":50.4,"y":100}],"circle":[{"x":80,"y":50},{"x":77.7163859753386,"y":61.48050297095269},{"x":71.21320343559643,"y":71.21320343559643},{"x":61.4805029709527,"y":77.7163859753386},{"x":50,"y":80},{"x":38.51949702904731,"y":77.7163859753386},{"x":28.786796564403577,"y":71.21320343559643},{"x":22.283614024661397,"y":61.4805029709527},{"x":20,"y":50.00000000000001},{"x":22.283614024661393,"y":38.51949702904731},{"x":28.78679656440357,"y":28.786796564403577},{"x":38.51949702904729,"y":22.283614024661404},{"x":49.99999999999999,"y":20},{"x":61.4805029709527,"y":22.2836140246614},{"x":71.21320343559643,"y":28.78679656440357},{"x":77.7163859753386,"y":38.51949702904729},{"x":80,"y":49.99999999999999}],"arc":[{"x":80,"y":50},{"x":79.63065021785414,"y":54.69303395120693},{"x":78.53169548885461,"y":59.27050983124842},{"x":76.73019572565104,"y":63.6197149921864},{"x":74.27050983124843,"y":67.6335575687742},{"x":71.21320343559643,"y":71.21320343559643},{"x":67.6335575687742,"y":74.27050983124843},{"x":63.6197149921864,"y":76.73019572565103},{"x":59.270509831248425,"y":78.53169548885461},{"x":54.69303395120693,"y":79.63065021785414},{"x":50,"y":80}],"rect":[{"x":0,"y":0},{"x":40,"y":0.3},{"x":100,"y":0},{"x":100.2,"y":30},{"x":100,"y":60},{"x":40,"y":60.3},{"x":0,"y":60},{"x":-0.2,"y":30},{"x":0,"y":0}],"lsh":[{"x":0,"y":0},{"x":0,"y":20},{"x":0,"y":50.2},{"x":30,"y":50},{"x":60,"y":50}],"A":[{"x":0,"y":0},{"x":25,"y":0.05},{"x":50,"y":0.1}],"B":[{"x":55,"y":0},{"x":75,"y":0.05},{"x":100,"y":0.1}],"C":[{"x":0,"y":40},{"x":50,"y":40},{"x":100,"y":40}],"fit":[{"x":80,"y":50},{"x":50,"y":80},{"x":20,"y":50},{"x":50,"y":20}]}"##,
    );
    let o = Opt::default();
    assert_eq!(
        stringify(&clean_stroke(&inp["line1"], &o)),
        stringify(&want(r##"{"kind":"line","entity":{"type":"line","x1":0,"y1":10,"x2":100,"y2":10},"score":0.998}"##))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["tilt"], &o)),
        stringify(&want(r##"{"kind":"line","entity":{"type":"line","x1":0,"y1":1.5,"x2":100,"y2":1.5},"score":0.9995004495953642}"##))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["vert"], &o)),
        stringify(&want(r##"{"kind":"line","entity":{"type":"line","x1":50.2,"y1":0,"x2":50.2,"y2":100},"score":1}"##))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["circle"], &o)),
        stringify(&want(
            r##"{"kind":"circle","entity":{"type":"circle","cx":50,"cy":50,"r":30.000000000000004},"score":0.9999999999999999}"##
        ))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["arc"], &o)),
        stringify(&want(
            r##"{"kind":"arc","entity":{"type":"arc","cx":49.99999999999987,"cy":49.99999999999988,"r":30.000000000000174,"a0":4.0264088359738836e-15,"a1":1.5707963267948923},"score":0.9999999999999991}"##
        ))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["rect"], &o)),
        stringify(&want(
            r##"{"kind":"rect","entity":{"type":"poly","closed":true,"pts":[{"x":1.83697019872103e-15,"y":0,"b":0},{"x":100,"y":0,"b":0},{"x":100,"y":59.99999999999999,"b":0},{"x":0,"y":60.00000000000001,"b":0}]},"score":0.9}"##
        ))
    );
    assert_eq!(
        stringify(&clean_stroke(&inp["lsh"], &o)),
        stringify(&want(
            r##"{"kind":"poly","entity":{"type":"poly","closed":false,"pts":[{"x":-1.5369317329299284e-15,"y":0,"b":0},{"x":1.5308084989341915e-15,"y":50.1,"b":0},{"x":60,"y":50.1,"b":0}]},"score":0.7}"##
        ))
    );
    assert_eq!(stringify(&clean_stroke(&inp["short1"], &o)), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_stroke(&inp["deg"], &o)), stringify(&want(r##"null"##)));
    let flat = Opt { ortho_deg: 0.0, ..Opt::default() };
    assert_eq!(
        stringify(&clean_stroke(&inp["tilt"], &flat)),
        stringify(&want(r##"{"kind":"line","entity":{"type":"line","x1":0,"y1":0,"x2":100,"y2":3},"score":0.9995004495953642}"##))
    );
    assert_eq!(stringify(&fit_circle(&inp["fit"])), stringify(&want(r##"{"cx":50,"cy":50,"r":30,"rms":0}"##)));
    let ab = json!([inp["A"].clone(), inp["B"].clone()]);
    assert_eq!(
        stringify(&clean_sketch(&ab, &[], &o)),
        stringify(&want(
            r##"{"adds":[{"type":"line","x1":0,"y1":0.05,"x2":55,"y2":0.05},{"type":"line","x1":55,"y1":0.05,"x2":100,"y2":0.05}],"report":[{"kind":"line","score":1,"joined":1},{"kind":"line","score":1,"joined":1}],"tol":6.000002999999251}"##
        ))
    );
    let c = json!([inp["C"].clone()]);
    assert_eq!(
        stringify(&clean_sketch(&c, &[], &o)),
        stringify(&want(
            r##"{"adds":[{"type":"line","x1":0,"y1":40,"x2":100,"y2":40}],"report":[{"kind":"line","score":1,"joined":0}],"tol":6}"##
        ))
    );
    let wide = Opt { tol: Some(50.0), ..Opt::default() };
    assert_eq!(
        stringify(&clean_sketch(&c, &[], &wide)),
        stringify(&want(
            r##"{"adds":[{"type":"line","x1":0,"y1":40,"x2":100,"y2":40}],"report":[{"kind":"line","score":1,"joined":0}],"tol":50}"##
        ))
    );
    let t = clean_sketch(&c, &[Pt { x: 103.0, y: 41.0 }], &o);
    let line = t.get("adds").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    assert_eq!(line.get("x2").and_then(Value::as_f64), Some(103.0));
    assert_eq!(line.get("y2").and_then(Value::as_f64), Some(41.0));
    assert_eq!(
        t.get("report").and_then(Value::as_array).and_then(|a| a.first()).and_then(|r| r.get("joined")).and_then(Value::as_f64),
        Some(1.0)
    );
}

#[test]
fn apply_sketch_adds_entities_in_one_undo_step() {
    use cc_markup::model::Store;
    let mut s = Store::new();
    let base = json!({"sheet": "f1:0", "style": {"color": "#d0021b", "width": 1.0}, "author": "Ada"});
    let base = base.as_object().unwrap();
    let adds = vec![json!({"type": "line", "pts": [[0, 0], [10, 0]]})];
    let ids = s.apply_sketch(&adds, "SKETCHFIX", base).unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(s.markups.len(), 1);
    assert_eq!(s.markups[&ids[0]].author, "Ada");
    assert!(s.undo().is_some());
    assert!(s.markups.is_empty());
}
