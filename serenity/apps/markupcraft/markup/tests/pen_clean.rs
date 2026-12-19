//! `pen-clean.js` against the JS module run under node: fieldsFor for every entity type and cleanPens over a mixed list
//! (pens on two sheets, a locked pen, a non-pen markup, a one-point scribble, a joined go).

use cc_markup::json::stringify;
use cc_markup::pen_clean::*;
use cc_markup::sketch::Opt;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_pen_cleaning() {
    let markups = want(
        r##"[{"id":"m1","type":"pen","sheet":"s1","pts":[[0,10],[10,10.2],[50,9.9],[100,10]]},{"id":"m2","type":"pen","sheet":"s1","pts":[[80,50],[77.7163859753386,61.48050297095269],[71.21320343559643,71.21320343559643],[61.4805029709527,77.7163859753386],[50,80],[38.51949702904731,77.7163859753386],[28.786796564403577,71.21320343559643],[22.283614024661397,61.4805029709527],[20,50.00000000000001],[22.283614024661393,38.51949702904731],[28.78679656440357,28.786796564403577],[38.51949702904729,22.283614024661404],[49.99999999999999,20],[61.4805029709527,22.2836140246614],[71.21320343559643,28.78679656440357],[77.7163859753386,38.51949702904729],[80,49.99999999999999]]},{"id":"m3","type":"pen","sheet":"s1","pts":[[0,0],[0,20],[0,50.2],[30,50],[60,50]]},{"id":"m4","type":"pen","sheet":"s1","pts":[[0,0],[40,0.3],[100,0],[100.2,30],[100,60],[40,60.3],[0,60],[-0.2,30],[0,0]]},{"id":"m5","type":"pen","sheet":"s1","pts":[[80,50],[79.63065021785414,54.69303395120693],[78.53169548885461,59.27050983124842],[76.73019572565104,63.6197149921864],[74.27050983124843,67.6335575687742],[71.21320343559643,71.21320343559643],[67.6335575687742,74.27050983124843],[63.6197149921864,76.73019572565103],[59.270509831248425,78.53169548885461],[54.69303395120693,79.63065021785414],[50,80]]},{"id":"m6","type":"pen","sheet":"s1","locked":true,"pts":[[0,10],[10,10.2],[50,9.9],[100,10]]},{"id":"m7","type":"line","sheet":"s1","pts":[[0,10],[10,10.2],[50,9.9],[100,10]]},{"id":"m8","type":"pen","sheet":"s1","pts":[[0,0]]},{"id":"m9","type":"pen","sheet":"s2","pts":[[0,0],[25,0.05],[50,0.1]]},{"id":"m10","type":"pen","sheet":"s2","pts":[[55,0],[75,0.05],[100,0.1]]},{"id":"m11","type":"pen","sheet":"s2","pts":[[0,5],[100,5]]}]"##,
    );
    let got = clean_pens(&markups, &Opt::default());
    assert_eq!(
        stringify(&got),
        stringify(&want(
            r##"{"changes":[{"id":"m1","add":{"type":"line","pts":[[0,10],[100,10]]},"kind":"line","joined":0},{"id":"m2","add":{"type":"ellipse","rect":[19.999999999999996,19.999999999999996,80,80]},"kind":"circle","joined":0},{"id":"m3","add":{"type":"polyline","pts":[[1.83697019872103e-15,0],[1.5308084989341915e-15,50.1],[60,50.1]]},"kind":"poly","joined":1},{"id":"m4","add":{"type":"rect","rect":[0,0,100,60.00000000000001]},"kind":"rect","joined":0},{"id":"m5","add":{"type":"arc","pts":[[80.00000000000004,50],[71.21320343559643,71.21320343559643],[50,80.00000000000006]]},"kind":"arc","joined":0},{"id":"m9","add":{"type":"line","pts":[[0,5],[55,0.05]]},"kind":"line","joined":2},{"id":"m10","add":{"type":"line","pts":[[55,0.05],[100,5]]},"kind":"line","joined":2},{"id":"m11","add":{"type":"line","pts":[[0,5],[100,5]]},"kind":"line","joined":2}],"skipped":3}"##
        ))
    );
    assert_eq!(
        stringify(&fields_for(&want(r##"{"type":"line","x1":0,"y1":10,"x2":100,"y2":10}"##))),
        stringify(&want(r##"{"type":"line","pts":[[0,10],[100,10]]}"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(r##"{"type":"circle","cx":50,"cy":50,"r":30}"##))),
        stringify(&want(r##"{"type":"ellipse","rect":[20,20,80,80]}"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(r##"{"type":"arc","cx":50,"cy":50,"r":30,"a0":5.5,"a1":0.5}"##))),
        stringify(&want(
            r##"{"type":"arc","pts":[[71.2600932287378,28.83379023288824],[79.69977489801336,45.76639975820398],[76.32747685671119,64.38276615812609]]}"##
        ))
    );
    assert_eq!(
        stringify(&fields_for(&want(
            r##"{"type":"poly","closed":true,"pts":[{"x":0,"y":0,"b":0},{"x":100,"y":0,"b":0},{"x":100,"y":60,"b":0},{"x":0,"y":60,"b":0}]}"##
        ))),
        stringify(&want(r##"{"type":"rect","rect":[0,0,100,60]}"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(
            r##"{"type":"poly","closed":true,"pts":[{"x":0,"y":0,"b":0},{"x":100,"y":3,"b":0},{"x":100,"y":60,"b":0},{"x":0,"y":60,"b":0}]}"##
        ))),
        stringify(&want(r##"{"type":"polygon","pts":[[0,0],[100,3],[100,60],[0,60]]}"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(
            r##"{"type":"poly","closed":false,"pts":[{"x":0,"y":0,"b":0},{"x":10,"y":0,"b":0},{"x":10,"y":10,"b":0}]}"##
        ))),
        stringify(&want(r##"{"type":"polyline","pts":[[0,0],[10,0],[10,10]]}"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(r##"{"type":"poly","closed":true,"pts":[{"x":0,"y":0,"b":0},{"x":10,"y":0,"b":0}]}"##))),
        stringify(&want(r##"null"##))
    );
    assert_eq!(
        stringify(&fields_for(&want(r##"{"type":"poly","closed":true,"pts":[{"x":0,"y":0,"b":0}]}"##))),
        stringify(&want(r##"null"##))
    );
    assert_eq!(stringify(&clean_pens(&want("[]"), &Opt::default())), stringify(&want(r##"{"changes":[],"skipped":0}"##)));
}

#[test]
fn clean_pen_markups_replaces_a_pen_and_undoes_it() {
    use cc_markup::model::Store;
    use serde_json::json;
    let mut s = Store::new();
    let f = json!({"sheet": "s1", "type": "pen", "pts": [[0, 10], [10, 10.2], [50, 9.9], [100, 10]], "author": "Ada"});
    let mk = s.change("add", |tx| tx.add_fields(f.as_object().unwrap())).unwrap();
    let made = s.clean_pen_markups(&[mk.clone()], &Opt::default(), "PENFIX").unwrap();
    assert_eq!(made.len(), 1);
    assert!(s.get(&mk.id).is_none());
    assert!(s.get(&made[0]).is_some());
    assert!(s.undo().is_some());
    assert!(s.get(&mk.id).is_some());
}
