//! `learn-apply.js` against the JS module run under node on the same clips, models and learn sections: repeatPlan,
//! alreadyThere (the 0.5 spot threshold), repeatOnSheets (one undo step with items, marks and learn), patternClip,
//! applySet, applyAssembly and changeLearn. Math.random is stubbed to 0.37 and the clock to 2026-12-01T00:00:00Z.

use cc_takeoff::clipboard::read_clip;
use cc_takeoff::jv::stringify;
use cc_takeoff::learn_apply::*;
use cc_takeoff::model::Takeoff;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}
fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const AT: &str = "2026-12-01T00:00:00Z";

const BASE_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10}"##;
const WIRE_MAIN: &str = r##"{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":55,"y":15},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"item":"i1","kind":"count","pts":[[10,20]]},{"item":"i2","kind":"linear","pts":[[10,10],[50,10]],"area":"a1","group":"g1","flag":"rev"},{"item":"i3","kind":"count","pts":[[100,20]]}]}"##;
const WIRE_COUNT: &str = r##"{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":10,"y":20},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"}],"marks":[{"item":"i1","kind":"count","pts":[[10,20]]}]}"##;
const PLAN_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]},{"id":"m8","item":"i1","sheet":"h:8","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10}"##;
const TARGETS: &str = r##"[{"key":"h:0","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0.25,"label":"1/4in"},{"key":"h:1","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0.25,"label":"1/4in"},{"key":"h:2","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0.5,"label":"1/2in"},{"key":"h:3","view":[0,0,792,612],"userUnit":1,"ftPerUnit":0.25,"label":"1/4in"},{"key":"h:4","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0,"label":""},{"key":"h:5","view":null,"userUnit":1,"ftPerUnit":0.25,"label":"x"},{"key":"h:6","view":[0,0,612,792],"userUnit":1,"ftPerUnit":null,"label":""},{"key":"h:7","view":[0,0,612,792],"userUnit":2,"ftPerUnit":0.25,"label":"1/4in"},{"key":"h:8","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0.25,"label":"1/4in"},{"key":"h:9","view":[0,0,612,792],"userUnit":1,"ftPerUnit":0.25,"label":"1/4in"}]"##;
const WIRE_C: &str = r##"{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813150,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":5,"y":5},"items":[{"heightFt":9,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF","conds":[{"kind":"area","unit":"SF","waste":0,"mat":0,"lab":0}]}],"marks":[{"item":"i1","kind":"area","pts":[[0,0],[10,0],[10,10]]}]}"##;
const STATE_C: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"items":[{"heightFt":9,"waste":0,"mat":0,"lab":0,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"}],"marks":[],"seq":5}"##;
const CLIP_FIX: &str = r##"{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":55,"y":15},"items":[{"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[]},{"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF","heightFt":9,"waste":5,"mat":10,"lab":20,"components":[]},{"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}},{"id":"iFix","name":"Lump","type":"fixed","color":"#999999","unit":"LS","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"qty":5,"area":"a1","origin":{"app":"x","project":"p","key":"lump"}}],"marks":[{"item":"i1","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"item":"i2","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"flag":"rev"},{"item":"i3","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}]}"##;
const SET_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":7,"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"door ","type":"count","color":"#1F77B4","unit":"EA"}],"marks":[]}"##;
const SET: &str = r##"{"id":"k1","name":"Kitchen","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[]},{"name":"Sink","type":"count","color":"#00FF00","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"name":"Basin","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}]},{"name":"Wall","type":"linear","color":"#0000FF","unit":"LF","heightFt":9,"waste":0,"mat":0,"lab":0,"components":[]}]}"##;
const ASM_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":4,"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"wall assm ","type":"linear","color":"#1F77B4","unit":"LF"}],"marks":[]}"##;
const ASM: &str = r##"{"name":"Wall Assm","type":"linear","uses":3,"jobs":["j1"],"last":"2026-12-01T00:00:00Z","item":{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"name":"Stud","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"name":"Wall Assm","type":"linear","color":"#123456","unit":"LF"}}"##;
const ALREADY_STATES: &str = r##"{"exact":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"x1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"half":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"x1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10.3,"y":20.4}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"over":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"x1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10.31,"y":20.4}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"name":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i9","name":" door ","type":"count","color":"#1F77B4","unit":"EA"}],"marks":[{"id":"x1","item":"i9","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"type":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i9","name":"Door","type":"linear","color":"#1F77B4","unit":"LF"}],"marks":[{"id":"x1","item":"i9","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"kind":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"x1","item":"i1","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"sheet":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"x1","item":"i1","sheet":"h:9","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10},"emptyMarks":{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10}}"##;
const EXP_REPEATPLAN: &str = r##"{"sheets":["h:1","h:8","h:9"],"skipped":[{"key":"h:0","why":"It is already there."},{"key":"h:2","why":"The copied marks were taken off at 1/4in and this sheet is at 1/2in. Pasting them here would change their lengths and areas, so TakeoffCraft does not. Paste them on a sheet with the same scale."},{"key":"h:3","why":"Paste in place needs a sheet the same size as the one you copied from (8.5\" × 11\"); this one is 11\" × 8.5\". Use Paste and click where the copy goes."},{"key":"h:4","why":"This sheet has no scale yet. Lengths and areas depend on the scale, so give this sheet one first (a preset or Calibrate), then paste."},{"key":"h:5","why":"Paste in place needs to know the size of both sheets. Use Paste and click where the copy goes."},{"key":"h:6","why":"This sheet has no scale yet. Lengths and areas depend on the scale, so give this sheet one first (a preset or Calibrate), then paste."},{"key":"h:7","why":"Paste in place needs a sheet the same size as the one you copied from (8.5\" × 11\"); this one is 17\" × 22\". Use Paste and click where the copy goes."}]}"##;
const EXP_REPEATPLANCOUNT: &str = r##"{"sheets":["h:1","h:2","h:4","h:6","h:9"],"skipped":[{"key":"h:0","why":"It is already there."},{"key":"h:3","why":"Paste in place needs a sheet the same size as the one you copied from (8.5\" × 11\"); this one is 11\" × 8.5\". Use Paste and click where the copy goes."},{"key":"h:5","why":"Paste in place needs to know the size of both sheets. Use Paste and click where the copy goes."},{"key":"h:7","why":"Paste in place needs a sheet the same size as the one you copied from (8.5\" × 11\"); this one is 17\" × 22\". Use Paste and click where the copy goes."},{"key":"h:8","why":"It is already there."}]}"##;
const EXP_REPEATA: &str = r##"{"marks":6,"sheets":2,"items":[]}"##;
const EXP_REPEATA_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]},{"id":"m11","item":"i1","sheet":"h:1","kind":"count","pts":[{"x":10,"y":20}],"holes":[],"area":"a2"},{"id":"m12","item":"i2","sheet":"h:1","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a2"},{"id":"m13","item":"i3","sheet":"h:1","kind":"count","pts":[{"x":100,"y":20}],"holes":[],"area":"a2"},{"id":"m14","item":"i1","sheet":"h:2","kind":"count","pts":[{"x":10,"y":20}],"holes":[],"area":"a2"},{"id":"m15","item":"i2","sheet":"h:2","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a2"},{"id":"m16","item":"i3","sheet":"h:2","kind":"count","pts":[{"x":100,"y":20}],"holes":[],"area":"a2"}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":16}"##;
const EXP_REPEATA_UNDOLABEL: &str = r##""Repeat on 2 pages""##;
const EXP_REPEATA_AFTERUNDO: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10}"##;
const EXP_REPEATB: &str = r##"{"marks":3,"sheets":1,"items":["i11"]}"##;
const EXP_REPEATB_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i9","name":"Window","type":"area","color":"#00AA00","unit":"SF"},{"id":"i11","name":"Window (copy)","type":"count","color":"#FF0000","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c12","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"given":2}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]},{"id":"m13","item":"i1","sheet":"h:1","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m14","item":"i2","sheet":"h:1","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[]},{"id":"m15","item":"i11","sheet":"h:1","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":15,"learn":{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[{"id":"r1db","name":"Pattern A","clip":{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":55,"y":15},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"item":"i1","kind":"count","pts":[[10,20]]},{"item":"i2","kind":"linear","pts":[[10,10],[50,10]],"area":"a1","group":"g1","flag":"rev"},{"item":"i3","kind":"count","pts":[[100,20]]}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}}"##;
const EXP_REPEATB_UNDOLABEL: &str = r##""Repeat on 1 page""##;
const EXP_REPEATB_AFTERUNDO: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i9","name":"Window","type":"area","color":"#00AA00","unit":"SF"}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":10}"##;
const EXP_REPEATB2: &str = r##"{"marks":1,"sheets":1,"items":[]}"##;
const EXP_REPEATB2_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]},{"id":"m11","item":"i1","sheet":"h:1","kind":"count","pts":[{"x":10,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":11,"learn":{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[{"id":"r9","name":"Old","clip":{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":10,"y":20},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"}],"marks":[{"item":"i1","kind":"count","pts":[[10,20]]}]},"uses":3,"at":"2026-12-01T00:00:00Z"}]}}"##;
const EXP_REPEATC: &str = r##"false"##;
const EXP_REPEATC_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"items":[{"heightFt":9,"waste":0,"mat":0,"lab":0,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"}],"marks":[],"seq":5}"##;
const EXP_REPEATC_CANUNDO: &str = r##"true"##;
const EXP_REPEATE: &str = r##"{"marks":3,"sheets":1,"items":["i11"]}"##;
const EXP_REPEATE_STATE: &str = r##"{"name":"T","files":[],"sheets":{"h:0":{"scale":{"ftPerUnit":0.25,"label":"1/4in"}}},"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA"},{"heightFt":9,"waste":5,"mat":10,"lab":20,"components":[],"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF"},{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}},{"id":"i11","name":"Lump","type":"fixed","color":"#999999","unit":"LS","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"qty":5}],"marks":[{"id":"m1","item":"i1","sheet":"h:0","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m2","item":"i2","sheet":"h:0","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"area":"a1","group":"g1","flag":"rev"},{"id":"m3","item":"i3","sheet":"h:0","kind":"count","pts":[{"x":100,"y":20}],"holes":[]},{"id":"m12","item":"i1","sheet":"h:1","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"id":"m13","item":"i2","sheet":"h:1","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[]},{"id":"m14","item":"i3","sheet":"h:1","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}],"areas":[{"id":"a1","name":"Area 1"},{"id":"a2","name":"Area 2"}],"groups":[{"id":"g1","name":"Typical"}],"seq":14}"##;
const EXP_REPEATEMPTY: &str = r##"[false,false]"##;
const EXP_REPEATEMPTY_CANUNDO: &str = r##"true"##;
const EXP_REPEATMARKSERR: &str = r##""Too many marks.""##;
const EXP_REPEATITEMSERR: &str = r##""Too many items.""##;
const EXP_PATTERNCLIP: &str = r##"{"ok":true,"warnings":[],"clip":{"format":"takeoffcraft-clip","version":1,"source":"","copiedAt":1797497813144,"sheet":{"ftPerUnit":0.25,"label":"1/4in","view":[0,0,612,792],"userUnit":1},"anchor":{"x":55,"y":15},"items":[{"id":"i1","name":"Door","type":"count","color":"#1F77B4","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[]},{"id":"i2","name":"Wall","type":"linear","color":"#2CA02C","unit":"LF","heightFt":9,"waste":5,"mat":10,"lab":20,"components":[]},{"id":"i3","name":"Window","type":"count","color":"#FF0000","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Glass","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}],"given":2,"origin":{"app":"x","project":"p","key":"win","at":"2026-01-01T00:00:00Z"}}],"marks":[{"item":"i1","kind":"count","pts":[{"x":10,"y":20}],"holes":[]},{"item":"i2","kind":"linear","pts":[{"x":10,"y":10},{"x":50,"y":10}],"holes":[],"flag":"rev"},{"item":"i3","kind":"count","pts":[{"x":100,"y":20}],"holes":[]}]}}"##;
const EXP_PATTERNCLIPBAD: &str = r##"{"ok":false,"error":"The clipboard does not hold TakeoffCraft marks."}"##;
const EXP_APPLYSET: &str = r##"{"ids":["i8","i10"],"have":["Door"]}"##;
const EXP_APPLYSET_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":10,"items":[{"heightFt":0,"waste":0,"mat":0,"lab":0,"components":[],"id":"i1","name":"door ","type":"count","color":"#1F77B4","unit":"EA"},{"id":"i8","name":"Sink","type":"count","color":"#00FF00","unit":"EA","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c9","name":"Basin","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}]},{"id":"i10","name":"Wall","type":"linear","color":"#0000FF","unit":"LF","heightFt":9,"waste":0,"mat":0,"lab":0,"components":[]}],"marks":[]}"##;
const EXP_APPLYSET_UNDOLABEL: &str = r##""Add the set Kitchen""##;
const EXP_APPLYSETNONE: &str = r##"{"ids":[],"have":["Door","Sink","Wall"]}"##;
const EXP_APPLYSETNONE_CANUNDO: &str = r##"true"##;
const EXP_APPLYASMHAVE: &str = r##"null"##;
const EXP_APPLYASMHAVE_CANUNDO: &str = r##"true"##;
const EXP_APPLYASMADD: &str = r##""i5""##;
const EXP_APPLYASMADD_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":6,"items":[{"id":"i5","name":"Wall Assm","type":"linear","color":"#123456","unit":"LF","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c6","name":"Stud","unit":"EA","formula":"1","waste":0,"mat":0,"lab":0}]}],"marks":[]}"##;
const EXP_APPLYASMADD_UNDOLABEL: &str = r##""Add the assembly Wall Assm""##;
const EXP_APPLYASMAGAIN: &str = r##"null"##;
const EXP_CHANGELEARNADD: &str = r##"true"##;
const EXP_CHANGELEARNADD_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":0,"items":[],"marks":[],"learn":{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[],"off":true}}"##;
const EXP_CHANGELEARNADD_UNDOLABEL: &str = r##""Learn on""##;
const EXP_CHANGELEARNCANCEL: &str = r##"false"##;
const EXP_CHANGELEARNCANCEL_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":0,"items":[],"marks":[]}"##;
const EXP_CHANGELEARNCANCEL_CANUNDO: &str = r##"true"##;
const EXP_CHANGELEARNOFF: &str = r##"true"##;
const EXP_CHANGELEARNOFF_STATE: &str = r##"{"name":"T","files":[],"sheets":{},"areas":[],"seq":0,"items":[],"marks":[],"learn":{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[]}}"##;
const EXP_LABELS: &str = r##"{"set":"Add the set Kitchen","asm":"Add the assembly Wall Assm"}"##;
const EXP_ALREADY: &str =
    r##"{"exact":true,"half":true,"over":false,"name":true,"type":false,"kind":false,"sheet":false,"emptyMarks":true}"##;

#[test]
fn the_repeat_plan_and_already_there() {
    let base = want(BASE_STATE);
    let wire_main = want(WIRE_MAIN);
    let wire_count = want(WIRE_COUNT);
    let clip_main = read_clip(&wire_main).map(|r| r.clip).unwrap_or(Value::Null);
    let clip_count = read_clip(&wire_count).map(|r| r.clip).unwrap_or(Value::Null);
    let plan_state = want(PLAN_STATE);
    let targets = want(TARGETS);
    let targets = targets.as_array().cloned().unwrap_or_default();
    assert_eq!(SAME_SPOT, 0.5);
    assert!(same(&repeat_plan(&clip_main, &targets, &plan_state), &want(EXP_REPEATPLAN)));
    assert!(same(&repeat_plan(&clip_count, &targets, &plan_state), &want(EXP_REPEATPLANCOUNT)));
    let states = want(ALREADY_STATES);
    let expected = want(EXP_ALREADY);
    for k in ["exact", "half", "over", "name", "type", "kind", "sheet", "emptyMarks"] {
        let state = states.get(k).cloned().unwrap_or(Value::Null);
        let clip = if k == "emptyMarks" { json!({ "items": [], "marks": [] }) } else { clip_count.clone() };
        let got = already_there(&clip, &Value::from("h:0"), &state);
        assert_eq!(got, expected.get(k).and_then(Value::as_bool).unwrap_or(false), "{k}");
    }
    let _ = base;
}

#[test]
fn the_repeat_on_sheets_and_pattern_clip() {
    let base = want(BASE_STATE);
    let wire_main = want(WIRE_MAIN);
    let wire_count = want(WIRE_COUNT);
    let clip_main = read_clip(&wire_main).map(|r| r.clip).unwrap_or(Value::Null);
    let clip_count = read_clip(&wire_count).map(|r| r.clip).unwrap_or(Value::Null);
    let rnd = &mut || 0.37f64;
    // A: every item exists; the area option is set; the default label; undo
    let mut model = Takeoff::new(base.clone());
    let opts = RepeatOpts { area: Some(Value::from("a2")), ..RepeatOpts::default() };
    let r = repeat_on_sheets(&mut model, &clip_main, &["h:1".to_string(), "h:2".to_string()], &opts, AT, rnd).ok().flatten();
    assert!(same(&r.unwrap_or(Value::Null), &want(EXP_REPEATA)));
    assert!(same(&model.state, &want(EXP_REPEATA_STATE)));
    assert_eq!(model.undo().unwrap_or_default(), want(EXP_REPEATA_UNDOLABEL).as_str().unwrap_or(""));
    assert!(same(&model.state, &want(EXP_REPEATA_AFTERUNDO)));
    // B: a missing item is added as "Window (copy)"; the learn section saves the pattern in the same step
    let mut st = base.clone();
    if let Some(items) = st.get_mut("items").and_then(Value::as_array_mut) {
        items.retain(|i| i.get("id").and_then(Value::as_str) != Some("i3"));
        items.push(json!({ "heightFt": 0, "waste": 0, "mat": 0, "lab": 0, "components": [], "id": "i9", "name": "Window", "type": "area", "color": "#00AA00", "unit": "SF" }));
    }
    let mut model = Takeoff::new(st);
    let opts = RepeatOpts { learn: Some(json!({ "name": "Pattern A" })), wire: Some(wire_main.clone()), ..RepeatOpts::default() };
    let r = repeat_on_sheets(&mut model, &clip_main, &["h:1".to_string()], &opts, AT, rnd).ok().flatten();
    assert!(same(&r.unwrap_or(Value::Null), &want(EXP_REPEATB)));
    assert!(same(&model.state, &want(EXP_REPEATB_STATE)));
    assert_eq!(model.undo().unwrap_or_default(), want(EXP_REPEATB_UNDOLABEL).as_str().unwrap_or(""));
    assert!(same(&model.state, &want(EXP_REPEATB_AFTERUNDO)));
    // B2: learn { id } counts an existing repeat used
    let mut st = base.clone();
    if let Some(so) = st.as_object_mut() {
        so.insert("learn".into(), json!({ "v": 1, "symbols": [], "sets": [], "asm": [], "repeats": [{ "id": "r9", "name": "Old", "clip": wire_count.clone(), "uses": 2, "at": "2026-01-01T00:00:00Z" }] }));
    }
    let mut model = Takeoff::new(st);
    let opts = RepeatOpts { learn: Some(json!({ "id": "r9" })), ..RepeatOpts::default() };
    let r = repeat_on_sheets(&mut model, &clip_count, &["h:1".to_string()], &opts, AT, rnd).ok().flatten();
    assert!(same(&r.unwrap_or(Value::Null), &want(EXP_REPEATB2)));
    assert!(same(&model.state, &want(EXP_REPEATB2_STATE)));
    // C: a mark of a kind the target item lacks leaves nothing to do: false, no undo, no learn saved
    let wire_c = want(WIRE_C);
    let clip_c = read_clip(&wire_c).map(|r| r.clip).unwrap_or(Value::Null);
    let mut model = Takeoff::new(want(STATE_C));
    let opts = RepeatOpts { learn: Some(json!({ "name": "Cancel" })), wire: Some(wire_c), ..RepeatOpts::default() };
    let r = repeat_on_sheets(&mut model, &clip_c, &["h:1".to_string()], &opts, AT, rnd).ok().flatten();
    assert!(same(&json!(r.is_some()), &want(EXP_REPEATC)));
    assert!(same(&model.state, &want(EXP_REPEATC_STATE)));
    assert_eq!(model.can_undo(), !want(EXP_REPEATC_CANUNDO).as_bool().unwrap_or(false));
    // E: an added fixed item drops its area and origin; its marks are skipped (fixed has no kinds)
    let clip_fix = want(CLIP_FIX);
    let mut model = Takeoff::new(base.clone());
    let r = repeat_on_sheets(&mut model, &clip_fix, &["h:1".to_string()], &RepeatOpts::default(), AT, rnd).ok().flatten();
    assert!(same(&r.unwrap_or(Value::Null), &want(EXP_REPEATE)));
    assert!(same(&model.state, &want(EXP_REPEATE_STATE)));
    // no marks or no keys: false and no undo step
    let mut model = Takeoff::new(base.clone());
    let empty = repeat_on_sheets(&mut model, &json!({ "items": [], "marks": [] }), &["h:1".to_string()], &RepeatOpts::default(), AT, rnd)
        .ok()
        .flatten();
    let no_keys = repeat_on_sheets(&mut model, &clip_main, &[], &RepeatOpts::default(), AT, rnd).ok().flatten();
    assert!(same(&json!([empty.is_some(), no_keys.is_some()]), &want(EXP_REPEATEMPTY)));
    assert_eq!(model.can_undo(), !want(EXP_REPEATEMPTY_CANUNDO).as_bool().unwrap_or(false));
    // the limits
    let mut st = base.clone();
    let ci = clip_count.get("items").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    let marks: Vec<Value> = (0..10001).map(|_| json!({ "item": "i1", "kind": "count", "pts": [{ "x": 0, "y": 0 }] })).collect();
    let big_clip = json!({ "items": [ci], "marks": marks });
    let keys20: Vec<String> = (0..20).map(|i| format!("k{i}")).collect();
    let err = repeat_on_sheets(&mut Takeoff::new(st.clone()), &big_clip, &keys20, &RepeatOpts::default(), AT, rnd).err();
    assert_eq!(err.unwrap_or_default(), want(EXP_REPEATMARKSERR).as_str().unwrap_or(""));
    let items: Vec<Value> = (0..2000).map(|i| json!({ "id": format!("x{i}"), "name": format!("X{i}"), "type": "count", "color": "#1F77B4", "unit": "EA", "heightFt": 0, "waste": 0, "mat": 0, "lab": 0, "components": [] })).collect();
    if let Some(so) = st.as_object_mut() {
        so.insert("items".into(), Value::Array(items));
    }
    let clip_new = json!({ "items": [{ "id": "i1", "name": "New", "type": "count", "color": "#1F77B4", "unit": "EA", "components": [], "heightFt": 0, "waste": 0, "mat": 0, "lab": 0 }], "marks": [{ "item": "i1", "kind": "count", "pts": [{ "x": 1, "y": 2 }], "holes": [] }] });
    let err = repeat_on_sheets(&mut Takeoff::new(st), &clip_new, &["h:1".to_string()], &RepeatOpts::default(), AT, rnd).err();
    assert_eq!(err.unwrap_or_default(), want(EXP_REPEATITEMSERR).as_str().unwrap_or(""));
    // patternClip
    let rep = json!({ "name": "P", "clip": wire_main });
    assert!(same(&pattern_clip(&rep), &want(EXP_PATTERNCLIP)));
    assert!(same(&pattern_clip(&json!({ "name": "P", "clip": {} })), &want(EXP_PATTERNCLIPBAD)));
    let _ = base;
}

#[test]
fn the_sets_assemblies_and_change_learn() {
    let set_state = want(SET_STATE);
    let set = want(SET);
    let mut model = Takeoff::new(set_state.clone());
    let r = apply_set(&mut model, &set, None).unwrap_or(Value::Null);
    assert!(same(&r, &want(EXP_APPLYSET)));
    assert!(same(&model.state, &want(EXP_APPLYSET_STATE)));
    assert_eq!(model.undo().unwrap_or_default(), want(EXP_APPLYSET_UNDOLABEL).as_str().unwrap_or(""));
    let mut st2 = set_state;
    if let Some(so) = st2.as_object_mut() {
        so.insert("items".into(), json!([
            { "heightFt": 0, "waste": 0, "mat": 0, "lab": 0, "components": [], "id": "i1", "name": "Door", "type": "count", "color": "#1F77B4", "unit": "EA" },
            { "heightFt": 0, "waste": 0, "mat": 0, "lab": 0, "components": [], "id": "i2", "name": "Sink", "type": "count", "color": "#2CA02C", "unit": "EA" },
            { "heightFt": 0, "waste": 0, "mat": 0, "lab": 0, "components": [], "id": "i3", "name": "Wall", "type": "linear", "color": "#0000FF", "unit": "LF" }
        ]));
    }
    let mut model2 = Takeoff::new(st2);
    let r =
        apply_set(&mut model2, &json!({ "id": "k2", "name": "Has all", "items": set.get("items").cloned().unwrap_or(Value::Null) }), None)
            .unwrap_or(Value::Null);
    assert!(same(&r, &want(EXP_APPLYSETNONE)));
    assert_eq!(model2.can_undo(), !want(EXP_APPLYSETNONE_CANUNDO).as_bool().unwrap_or(false));
    // applyAssembly
    let asm = want(ASM);
    let mut model = Takeoff::new(want(ASM_STATE));
    let have = apply_assembly(&mut model, &asm).ok().flatten();
    assert_eq!(stringify(&json!(have)), stringify(&want(EXP_APPLYASMHAVE)));
    assert_eq!(model.can_undo(), !want(EXP_APPLYASMHAVE_CANUNDO).as_bool().unwrap_or(false));
    let mut model = Takeoff::new(json!({ "name": "T", "files": [], "sheets": {}, "areas": [], "seq": 4, "items": [], "marks": [] }));
    let added = apply_assembly(&mut model, &asm).ok().flatten();
    assert_eq!(stringify(&json!(added)), stringify(&want(EXP_APPLYASMADD)));
    assert!(same(&model.state, &want(EXP_APPLYASMADD_STATE)));
    let again = apply_assembly(&mut model, &asm).ok().flatten();
    assert_eq!(stringify(&json!(again)), stringify(&want(EXP_APPLYASMAGAIN)));
    assert_eq!(model.undo().unwrap_or_default(), want(EXP_APPLYASMADD_UNDOLABEL).as_str().unwrap_or(""));
    // changeLearn
    let empty_state = json!({ "name": "T", "files": [], "sheets": {}, "areas": [], "seq": 0, "items": [], "marks": [] });
    let mut model = Takeoff::new(empty_state.clone());
    let done = change_learn(&mut model, "Learn on", |l| {
        if let Some(o) = l.as_object_mut() {
            o.insert("off".into(), Value::Bool(true));
        }
        true
    })
    .unwrap_or(false);
    assert_eq!(stringify(&json!(done)), stringify(&want(EXP_CHANGELEARNADD)));
    assert!(same(&model.state, &want(EXP_CHANGELEARNADD_STATE)));
    assert_eq!(model.undo().unwrap_or_default(), want(EXP_CHANGELEARNADD_UNDOLABEL).as_str().unwrap_or(""));
    let mut model2 = Takeoff::new(empty_state);
    let done = change_learn(&mut model2, "Nope", |_| false).unwrap_or(false);
    assert_eq!(stringify(&json!(done)), stringify(&want(EXP_CHANGELEARNCANCEL)));
    assert!(same(&model2.state, &want(EXP_CHANGELEARNCANCEL_STATE)));
    assert_eq!(model2.can_undo(), !want(EXP_CHANGELEARNCANCEL_CANUNDO).as_bool().unwrap_or(false));
    let mut model3 = Takeoff::new(
        json!({ "name": "T", "files": [], "sheets": {}, "areas": [], "seq": 0, "items": [], "marks": [], "learn": { "v": 1, "symbols": [], "sets": [], "asm": [], "repeats": [], "off": true } }),
    );
    let done = change_learn(&mut model3, "Learn off", |l| {
        if let Some(o) = l.as_object_mut() {
            o.remove("off");
        }
        true
    })
    .unwrap_or(false);
    assert_eq!(stringify(&json!(done)), stringify(&want(EXP_CHANGELEARNOFF)));
    assert!(same(&model3.state, &want(EXP_CHANGELEARNOFF_STATE)));
    let labels = want(EXP_LABELS);
    assert_eq!(labels.get("set").and_then(Value::as_str), Some("Add the set Kitchen"));
}
