//! water-objects.js (C12): water mains as drawn things — the placed fittings, the ground-following layout, the
//! implicit junction fittings, the schedule and CSV, the plan items and the LandXML pipe network — against the
//! reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::water_objects::{
    FITTING_KINDS, MAX_FITTINGS, clean_fittings, cover_of, layer_defs, layout, scene_items, schedule, schedule_csv, water_from_network,
    water_network,
};
use serde_json::{Value, json};

fn pj(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

const RAW: &str = r#"{"nodes":[{"id":"r","name":"R","x":0,"y":0,"z":120,"demand":0,"kind":"reservoir","head":160},{"id":"j1","name":"J1","x":100,"y":0,"z":100,"demand":2,"kind":"junction"},{"id":"j2","name":"J2","x":200,"y":0,"z":99,"demand":2,"kind":"junction"},{"id":"j3","name":"J3","x":200,"y":100,"z":98,"demand":2,"kind":"junction"},{"id":"j4","name":"J4","x":300,"y":100,"z":97,"demand":2,"kind":"junction"},{"id":"j5","name":"J5","x":400,"y":100,"z":96,"demand":1,"kind":"junction"},{"id":"j6","name":"J6","x":200,"y":200,"z":97,"demand":1,"kind":"junction"}],"pipes":[{"id":"p1","name":"","a":"r","b":"j1","kind":"pipe","length":null,"d":200,"c":130,"minor":0,"status":"open"},{"id":"p2","name":"","a":"j1","b":"j2","kind":"pipe","length":null,"d":200,"c":130,"minor":0,"status":"open"},{"id":"p3","name":"","a":"j2","b":"j3","kind":"pipe","length":null,"d":200,"c":130,"minor":0,"status":"open"},{"id":"p4","name":"","a":"j3","b":"j4","kind":"pipe","length":null,"d":150,"c":130,"minor":0,"status":"open"},{"id":"p5","name":"","a":"j4","b":"j5","kind":"pipe","length":null,"d":100,"c":130,"minor":0,"status":"open"},{"id":"p6","name":"","a":"j3","b":"j6","kind":"pipe","length":null,"d":150,"c":130,"minor":0,"status":"open"}],"fittings":[{"id":"wf1","kind":"hydrant","host":{"node":"j2"},"name":"H-1"},{"id":"wf2","kind":"valve","host":{"pipe":"p2","t":0.25}},{"id":"wf3","kind":"hydrant","host":{"pipe":"p2","t":0.5}},{"id":"wf4","kind":"valve","host":{"node":"zz"}},{"id":"bad","kind":"valve","host":{"node":"j1"}},{"id":"wf5","kind":"rocket","host":{"node":"j1"}},{"id":"wf1","kind":"valve","host":{"node":"j1"}}]}"#;
const WANT_FITTINGS: &str = r#"[{"id":"wf1","kind":"hydrant","host":{"node":"j2"},"name":"H-1","note":""},{"id":"wf2","kind":"valve","host":{"pipe":"p2","t":0.25},"name":"","note":""}]"#;
const WANT_LAYOUT: &str = r#"{"pipes":[{"id":"p1","name":"p1","a":{"x":0,"y":0,"z":120},"b":{"x":100,"y":0,"z":98.8},"d":200,"len":100,"kind":"pipe","status":"open"},{"id":"p2","name":"p2","a":{"x":100,"y":0,"z":98.8},"b":{"x":200,"y":0,"z":97.8},"d":200,"len":100,"kind":"pipe","status":"open"},{"id":"p3","name":"p3","a":{"x":200,"y":0,"z":97.8},"b":{"x":200,"y":100,"z":96.8},"d":200,"len":100,"kind":"pipe","status":"open"},{"id":"p4","name":"p4","a":{"x":200,"y":100,"z":96.8},"b":{"x":300,"y":100,"z":95.8},"d":150,"len":100,"kind":"pipe","status":"open"},{"id":"p5","name":"p5","a":{"x":300,"y":100,"z":95.8},"b":{"x":400,"y":100,"z":94.8},"d":100,"len":100,"kind":"pipe","status":"open"},{"id":"p6","name":"p6","a":{"x":200,"y":100,"z":96.8},"b":{"x":200,"y":200,"z":95.8},"d":150,"len":100,"kind":"pipe","status":"open"}],"fixtures":[{"id":"wf1","kind":"hydrant","source":"placed","x":200,"y":0,"z":97.8,"dia":null,"name":"H-1","host":{"node":"j2"},"label":"H-1"},{"id":"wf2","kind":"valve","source":"placed","x":125,"y":0,"z":98.55,"dia":200,"name":"wf2","host":{"pipe":"p2","t":0.25},"label":""},{"id":"bend:j2","kind":"bend","dia":200,"angle":90,"source":"derived","x":200,"y":0,"z":97.8,"host":{"node":"j2"},"name":"J2","label":""},{"id":"tee:j3","kind":"tee","dia":200,"source":"derived","x":200,"y":100,"z":96.8,"host":{"node":"j3"},"name":"J3","label":""},{"id":"reducer:j4","kind":"reducer","dia":150,"dia2":100,"source":"derived","x":300,"y":100,"z":95.8,"host":{"node":"j4"},"name":"J4","label":""},{"id":"cap:j5","kind":"cap","dia":100,"source":"derived","x":400,"y":100,"z":94.8,"host":{"node":"j5"},"name":"J5","label":""},{"id":"cap:j6","kind":"cap","dia":150,"source":"derived","x":200,"y":200,"z":95.8,"host":{"node":"j6"},"name":"J6","label":""}],"cover":1.2}"#;
const WANT_SCHEDULE: &str = r#"{"fittings":[{"kind":"bend","size":200,"count":1},{"kind":"cap","size":100,"count":1},{"kind":"cap","size":150,"count":1},{"kind":"hydrant","size":null,"count":1},{"kind":"reducer","size":150,"count":1},{"kind":"tee","size":200,"count":1},{"kind":"valve","size":200,"count":1}],"pipes":[{"size":100,"count":1,"length":100},{"size":150,"count":2,"length":200},{"size":200,"count":3,"length":300}]}"#;
const WANT_CSV: &str = r#""[wm.sch.what],[wm.sch.size],[wm.sch.count],[wm.sch.length]\r\n[wm.sch.pipe],100 mm,1,100\r\n[wm.sch.pipe],150 mm,2,200\r\n[wm.sch.pipe],200 mm,3,300\r\n[wm.fit.bend],200 mm,1,\r\n[wm.fit.cap],100 mm,1,\r\n[wm.fit.cap],150 mm,1,\r\n[wm.fit.hydrant],—,1,\r\n[wm.fit.reducer],150 mm,1,\r\n[wm.fit.tee],200 mm,1,\r\n[wm.fit.valve],200 mm,1,\r\n""#;
const WANT_SCENE: &str = r#"[{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":0,"y":0},{"x":100,"y":0}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":50,"y":0.8,"mm":1.8,"rot":0,"align":"center","middle":true,"text":"200 mm"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":100,"y":0},{"x":200,"y":0}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":150,"y":0.8,"mm":1.8,"rot":0,"align":"center","middle":true,"text":"200 mm"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":200,"y":0},{"x":200,"y":100}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":199.2,"y":50,"mm":1.8,"rot":1.5707963267948966,"align":"center","middle":true,"text":"200 mm"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":200,"y":100},{"x":300,"y":100}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":250,"y":100.8,"mm":1.8,"rot":0,"align":"center","middle":true,"text":"150 mm"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":300,"y":100},{"x":400,"y":100}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":350,"y":100.8,"mm":1.8,"rot":0,"align":"center","middle":true,"text":"100 mm"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":200,"y":100},{"x":200,"y":200}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":199.2,"y":150,"mm":1.8,"rot":1.5707963267948966,"align":"center","middle":true,"text":"150 mm"},{"layer":"C-WATR-HYDR","kind":"arc","c":{"x":200,"y":0},"r":0.8,"a0":0,"a1":6.283185307179586},{"layer":"C-WATR-HYDR","kind":"poly","pts":[{"x":199.2,"y":0},{"x":200.8,"y":0}],"closed":false},{"layer":"C-WATR-HYDR","kind":"poly","pts":[{"x":200,"y":-0.8},{"x":200,"y":0.8}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":201.2,"y":0,"mm":1.8,"rot":0,"align":"left","middle":true,"text":"H-1"},{"layer":"C-WATR-VALV","kind":"poly","pts":[{"x":124.45,"y":-0.385},{"x":125.55,"y":0.385},{"x":125.55,"y":-0.385},{"x":124.45,"y":0.385}],"closed":true},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":199.67,"y":-0.33},{"x":200.33,"y":0.33}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":200.66,"y":-0.66,"mm":1.4,"rot":0,"align":"left","middle":true,"text":"90°"},{"layer":"C-WATR-FITT","kind":"arc","c":{"x":200,"y":100},"r":0.30250000000000005,"a0":0,"a1":6.283185307179586},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":299.45,"y":99.725},{"x":300.55,"y":99.89},{"x":300.55,"y":100.11},{"x":299.45,"y":100.275}],"closed":true},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":399.615,"y":99.615},{"x":400.385,"y":99.615},{"x":400.385,"y":100.385},{"x":399.615,"y":100.385}],"closed":true},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":199.615,"y":199.615},{"x":200.385,"y":199.615},{"x":200.385,"y":200.385},{"x":199.615,"y":200.385}],"closed":true}]"#;
const WANT_LAYOUT_FT: &str = r#"{"pipes":[{"id":"p","name":"p","a":{"x":0,"y":0,"z":6},"b":{"x":100,"y":0,"z":50},"d":8,"len":100,"kind":"pipe","status":"open"}],"fixtures":[{"id":"cap:a","kind":"cap","dia":8,"source":"derived","x":0,"y":0,"z":6,"host":{"node":"a"},"name":"A","label":""}],"cover":4}"#;
const WANT_NET: &str = r#"{"name":"Water mains","type":"water","structures":[{"id":"r","name":"R","x":0,"y":0,"dia":150,"rimShown":120,"sump":null},{"id":"j1","name":"J1","x":100,"y":0,"dia":150,"rimShown":100,"sump":null},{"id":"j2","name":"J2","x":200,"y":0,"dia":150,"rimShown":99,"sump":null,"desc":"Hydrant"},{"id":"j3","name":"J3","x":200,"y":100,"dia":150,"rimShown":98,"sump":null},{"id":"j4","name":"J4","x":300,"y":100,"dia":150,"rimShown":97,"sump":null},{"id":"j5","name":"J5","x":400,"y":100,"dia":150,"rimShown":96,"sump":null},{"id":"j6","name":"J6","x":200,"y":200,"dia":150,"rimShown":97,"sump":null}],"pipes":[{"id":"p1","name":"p1","from":"r","to":"j1","invUp":120,"invDn":98.8,"dia":200},{"id":"p2","name":"p2","from":"j1","to":"j2","invUp":98.8,"invDn":97.8,"dia":200},{"id":"p3","name":"p3","from":"j2","to":"j3","invUp":97.8,"invDn":96.8,"dia":200},{"id":"p4","name":"p4","from":"j3","to":"j4","invUp":96.8,"invDn":95.8,"dia":150},{"id":"p5","name":"p5","from":"j4","to":"j5","invUp":95.8,"invDn":94.8,"dia":100},{"id":"p6","name":"p6","from":"j3","to":"j6","invUp":96.8,"invDn":95.8,"dia":150}]}"#;
const WANT_FROMNET: &str = r#"{"nodes":[{"id":"wm1","name":"R","x":0,"y":0,"z":121.2,"demand":0,"kind":"junction"},{"id":"wm2","name":"J1","x":100,"y":0,"z":100,"demand":0,"kind":"junction"},{"id":"wm3","name":"J2","x":200,"y":0,"z":99,"demand":0,"kind":"junction"},{"id":"wm4","name":"J3","x":200,"y":100,"z":98,"demand":0,"kind":"junction"},{"id":"wm5","name":"J4","x":300,"y":100,"z":97,"demand":0,"kind":"junction"},{"id":"wm6","name":"J5","x":400,"y":100,"z":96,"demand":0,"kind":"junction"},{"id":"wm7","name":"J6","x":200,"y":200,"z":97,"demand":0,"kind":"junction"}],"pipes":[{"id":"wp1","name":"p1","a":"wm1","b":"wm2","kind":"pipe","length":null,"d":200,"status":"open"},{"id":"wp2","name":"p2","a":"wm2","b":"wm3","kind":"pipe","length":null,"d":200,"status":"open"},{"id":"wp3","name":"p3","a":"wm3","b":"wm4","kind":"pipe","length":null,"d":200,"status":"open"},{"id":"wp4","name":"p4","a":"wm4","b":"wm5","kind":"pipe","length":null,"d":150,"status":"open"},{"id":"wp5","name":"p5","a":"wm5","b":"wm6","kind":"pipe","length":null,"d":100,"status":"open"},{"id":"wp6","name":"p6","a":"wm4","b":"wm7","kind":"pipe","length":null,"d":150,"status":"open"}]}"#;
const EDGE_FIT: &str = r#"[{"id":"wf1","kind":"valve","host":{"node":"n1"},"dia":150,"name":"  Val\u0001ve  ","note":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"},{"id":"wf2","kind":"meter","host":{"pipe":"p1"},"dia":"150","name":"M"},{"id":"wf3","kind":"blowoff","host":{"pipe":"p1","t":2}},{"id":"wf4","kind":"airvalve","host":{"pipe":"p1","t":-1}},{"id":"wf5","kind":"valve","host":{"pipe":"p1","t":"x"}},{"id":"wf6","kind":"hydrant","host":{"node":"n1","pipe":"p1"}},{"id":"wf12345678901234567","kind":"valve","host":{"node":"n1"}},{"id":"wf7","kind":"valve","host":{"node":"n1"},"dia":0},{"id":"wf8","kind":"valve","host":{"node":"n1"},"dia":-5},null,5,"x",[],{"id":"wf9","kind":"valve","host":{}},{"id":"wf10","kind":"valve","host":{"pipe":"p2","t":0.5}}]"#;
const EDGE_WATER: &str = r#"{"nodes":[{"id":"n1","x":0,"y":0,"z":10,"kind":"junction"},{"id":"n2","x":50,"y":0,"z":9,"kind":"junction"}],"pipes":[{"id":"p1","a":"n1","b":"n2","kind":"pipe","d":100,"status":"open"},{"id":"p2","a":"n1","b":"n2","kind":"pump","status":"open"}]}"#;
const WANT_FIT2: &str = r#"[{"id":"wf1","kind":"valve","host":{"node":"n1"},"dia":150,"name":"Val ve","note":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"},{"id":"wf2","kind":"meter","host":{"pipe":"p1","t":0.5},"name":"M","note":""},{"id":"wf3","kind":"blowoff","host":{"pipe":"p1","t":1},"name":"","note":""},{"id":"wf4","kind":"airvalve","host":{"pipe":"p1","t":0},"name":"","note":""},{"id":"wf5","kind":"valve","host":{"pipe":"p1","t":0.5},"name":"","note":""},{"id":"wf6","kind":"hydrant","host":{"node":"n1"},"name":"","note":""},{"id":"wf7","kind":"valve","host":{"node":"n1"},"name":"","note":""},{"id":"wf8","kind":"valve","host":{"node":"n1"},"name":"","note":""},{"id":"wf10","kind":"valve","host":{"pipe":"p2","t":0.5},"name":"","note":""}]"#;
const WANT_LAYOUT2: &str = r#"{"pipes":[{"id":"p1","name":"p1","a":{"x":0,"y":0,"z":7},"b":{"x":50,"y":0,"z":6},"d":100,"len":50,"kind":"pipe","status":"open"},{"id":"p2","name":"p2","a":{"x":0,"y":0,"z":7},"b":{"x":50,"y":0,"z":6},"d":null,"len":50,"kind":"pump","status":"open"}],"fixtures":[{"id":"wf1","kind":"valve","source":"placed","x":0,"y":0,"z":7,"dia":150,"name":"Val ve","host":{"node":"n1"},"label":"Val ve"},{"id":"wf2","kind":"meter","source":"placed","x":25,"y":0,"z":6.5,"dia":100,"name":"M","host":{"pipe":"p1","t":0.5},"label":"M"},{"id":"wf3","kind":"blowoff","source":"placed","x":50,"y":0,"z":6,"dia":100,"name":"wf3","host":{"pipe":"p1","t":1},"label":""},{"id":"wf4","kind":"airvalve","source":"placed","x":0,"y":0,"z":7,"dia":100,"name":"wf4","host":{"pipe":"p1","t":0},"label":""},{"id":"wf5","kind":"valve","source":"placed","x":25,"y":0,"z":6.5,"dia":100,"name":"wf5","host":{"pipe":"p1","t":0.5},"label":""},{"id":"wf6","kind":"hydrant","source":"placed","x":0,"y":0,"z":7,"dia":null,"name":"wf6","host":{"node":"n1"},"label":""},{"id":"wf7","kind":"valve","source":"placed","x":0,"y":0,"z":7,"dia":null,"name":"wf7","host":{"node":"n1"},"label":""},{"id":"wf8","kind":"valve","source":"placed","x":0,"y":0,"z":7,"dia":null,"name":"wf8","host":{"node":"n1"},"label":""},{"id":"wf10","kind":"valve","source":"placed","x":25,"y":0,"z":6.5,"dia":null,"name":"wf10","host":{"pipe":"p2","t":0.5},"label":""},{"id":"cap:n1","kind":"cap","dia":100,"source":"derived","x":0,"y":0,"z":7,"host":{"node":"n1"},"name":"n1","label":""},{"id":"cap:n2","kind":"cap","dia":100,"source":"derived","x":50,"y":0,"z":6,"host":{"node":"n2"},"name":"n2","label":""}],"cover":3}"#;
const SCENE2: &str = r#"{"nodes":[{"id":"a","x":0,"y":0,"z":10,"kind":"junction","name":"A"},{"id":"b","x":100,"y":0,"z":10,"kind":"junction"}],"pipes":[{"id":"p1","a":"a","b":"b","kind":"pump","d":8,"status":"open"},{"id":"p2","a":"a","b":"b","kind":"pipe","d":0,"status":"open"}],"fittings":[{"id":"wf1","kind":"airvalve","host":{"node":"a"},"name":"","note":""},{"id":"wf2","kind":"blowoff","host":{"pipe":"p1","t":0.5},"name":"","note":""},{"id":"wf3","kind":"valve","host":{"pipe":"p1","t":0.5},"name":"","note":""}]}"#;
const WANT_SCENE2: &str = r#"[{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":0,"y":0},{"x":100,"y":0}],"closed":false},{"layer":"C-WATR-TEXT","kind":"text","x":50,"y":1.6,"mm":1.8,"rot":0,"align":"center","middle":true,"text":"8 mm <wm.pump>"},{"layer":"C-WATR-MAIN","kind":"poly","pts":[{"x":0,"y":0},{"x":100,"y":0}],"closed":false},{"layer":"C-WATR-VALV","kind":"poly","pts":[{"x":-1.1,"y":-0.77},{"x":1.1,"y":0.77},{"x":1.1,"y":-0.77},{"x":-1.1,"y":0.77}],"closed":true},{"layer":"C-WATR-TEXT","kind":"text","x":1.6500000000000001,"y":0,"mm":1.5,"rot":0,"align":"left","middle":true,"text":"<wm.fit.airvalve>"},{"layer":"C-WATR-VALV","kind":"poly","pts":[{"x":48.9,"y":-0.77},{"x":51.1,"y":0.77},{"x":51.1,"y":-0.77},{"x":48.9,"y":0.77}],"closed":true},{"layer":"C-WATR-TEXT","kind":"text","x":51.65,"y":0,"mm":1.5,"rot":0,"align":"left","middle":true,"text":"<wm.fit.blowoff>"},{"layer":"C-WATR-VALV","kind":"poly","pts":[{"x":48.9,"y":-0.77},{"x":51.1,"y":0.77},{"x":51.1,"y":-0.77},{"x":48.9,"y":0.77}],"closed":true},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":-0.77,"y":-0.77},{"x":0.77,"y":-0.77},{"x":0.77,"y":0.77},{"x":-0.77,"y":0.77}],"closed":true},{"layer":"C-WATR-FITT","kind":"poly","pts":[{"x":99.23,"y":-0.77},{"x":100.77,"y":-0.77},{"x":100.77,"y":0.77},{"x":99.23,"y":0.77}],"closed":true}]"#;
const WANT_CSV2: &str = r#""wm.sch.what,wm.sch.size,wm.sch.count,wm.sch.length\r\nwm.sch.pipe,100 in,2,12.35\r\n\"'=evil,wm.fit.=SUM(A1)\",1 in,2,\r\n\"'=evil,wm.fit.a,\"\"b\"\"\",—,1,\r\n\"'=evil,wm.fit.tab\tkind\",3 in,1,\r\n""#;
const NET2: &str = r#"{"nodes":[{"id":"x","name":"","x":1,"y":2,"z":null,"kind":"reservoir"},{"id":"y","name":"Y","x":5,"y":2,"z":9,"kind":"junction"}],"pipes":[{"id":"q","a":"x","b":"y","kind":"pipe","d":null,"status":"open"},{"id":"q2","a":"y","b":"x","kind":"pump","d":100,"status":"open"}],"fittings":[{"id":"wf1","kind":"hydrant","host":{"node":"y"},"name":"H"}]}"#;
const WANT_NET2: &str = r#"{"name":"Main","type":"water","structures":[{"id":"x","name":"x","x":1,"y":2,"dia":6,"rimShown":null,"sump":null},{"id":"y","name":"Y","x":5,"y":2,"dia":6,"rimShown":9,"sump":null,"desc":"Hydrant"}],"pipes":[{"id":"q","name":"q","from":"x","to":"y","invUp":51,"invDn":4,"dia":0}]}"#;
const FRO2: &str = r#"{"structures":[{"id":"s1","name":"S\u0001 1","x":1,"y":1,"rim":null},{"id":"s2","name":"","x":2,"y":2,"rim":20},{"id":"s3","x":3,"y":3,"rim":"no"}],"pipes":[{"id":"p","name":"","from":"s1","to":"s2","invUp":10,"invDn":12,"dia":0},{"id":"self","name":"self","from":"s1","to":"s1","invUp":5,"invDn":6,"dia":50},{"id":"ghost","name":"g","from":"s1","to":"zz","invUp":1,"invDn":2,"dia":80},{"id":"p2","name":"P2","from":"s2","to":"s3","invUp":30,"invDn":null,"dia":-1}]}"#;
const WANT_FROM2: &str = r#"{"nodes":[{"id":"wm1","name":"S  1","x":1,"y":1,"z":12,"demand":0,"kind":"junction"},{"id":"wm2","name":"","x":2,"y":2,"z":20,"demand":0,"kind":"junction"},{"id":"wm3","name":"","x":3,"y":3,"z":null,"demand":0,"kind":"junction"}],"pipes":[{"id":"wp1","name":"","a":"wm1","b":"wm2","kind":"pipe","length":null,"d":null,"status":"open"},{"id":"wp4","name":"P2","a":"wm2","b":"wm3","kind":"pipe","length":null,"d":null,"status":"open"}]}"#;

#[test]
fn the_water_objects_fittings_layout_schedule_plan_and_network() {
    assert_eq!(FITTING_KINDS, ["hydrant", "valve", "airvalve", "blowoff", "meter"]);
    assert_eq!(MAX_FITTINGS, 5000);
    assert_eq!(cover_of("ft"), 4.0);
    assert_eq!(cover_of("m"), 1.2);
    same(
        &layer_defs(),
        &pj(
            r#"[["C-WATR-MAIN","wm.layer.main",5],["C-WATR-HYDR","wm.layer.hydr",1],["C-WATR-VALV","wm.layer.valv",3],["C-WATR-FITT","wm.layer.fitt",6],["C-WATR-TEXT","wm.layer.text",7]]"#,
        ),
        "LAYER_DEFS",
    );
    let raw = pj(RAW);
    // ---- cleanFittings: a hydrant on a node and a valve on a pipe kept; bad ids / hosts / kinds / repeats dropped
    let fit = clean_fittings(raw.get("fittings"), &raw);
    same(&fit, &pj(WANT_FITTINGS), "cleanFittings");
    // edge cases: dia numeric positive only, t clamped / defaulted, non-objects dropped, notes bounded, name cleaned
    let edge = clean_fittings(Some(&pj(EDGE_FIT)), &pj(EDGE_WATER));
    same(&edge, &pj(WANT_FIT2), "cleanFittings edge cases");
    assert!(clean_fittings(None, &raw).as_array().is_some_and(|a| a.is_empty()), "no list: none");
    // ---- layout: the mains 1.2 m under ground, reservoir at its ground, the placed and derived fittings
    let water = json!({ "nodes": raw["nodes"], "pipes": raw["pipes"], "fittings": fit });
    let lay = layout(&water, "m", Some(1.2), None);
    near_same(&lay, &pj(WANT_LAYOUT), 1e-9, "layout m");
    let lay_ft = layout(
        &pj(
            r#"{"nodes":[{"id":"a","name":"A","x":0,"y":0,"z":10,"kind":"junction","demand":0},{"id":"b","x":100,"y":0,"z":null,"kind":"tank","demand":0}],"pipes":[{"id":"p","a":"a","b":"b","kind":"pipe","d":8,"status":"open"}]}"#,
        ),
        "ft",
        None,
        Some(&|x, _y| Some(50.0 + 0.0 * x)),
    );
    near_same(&lay_ft, &pj(WANT_LAYOUT_FT), 1e-9, "layout ft default cover, tank at ground, zAt for a null z");
    let edge_water = pj(EDGE_WATER);
    let edge = pj(EDGE_FIT);
    let w2 = json!({ "nodes": edge_water["nodes"], "pipes": edge_water["pipes"], "fittings": clean_fittings(Some(&edge), &edge_water) });
    near_same(&layout(&w2, "ft", Some(3.0), None), &pj(WANT_LAYOUT2), 1e-9, "layout cover override");
    // ---- schedule and CSV
    let sch = schedule(&lay["fixtures"], &lay["pipes"], "m");
    same(&sch, &pj(WANT_SCHEDULE), "schedule");
    let words = |k: &str| format!("[{k}]");
    assert_eq!(schedule_csv(&sch, "m", &words), pj(WANT_CSV).as_str().unwrap_or(""), "scheduleCsv");
    // formula guard and quoting
    let sched2 = pj(
        r#"{"fittings":[{"kind":"=SUM(A1)","size":1,"count":2},{"kind":"a,\"b\"","size":null,"count":1},{"kind":"tab\tkind","size":3,"count":1}],"pipes":[{"size":100,"count":2,"length":12.345678}]}"#,
    );
    let w2 = |k: &str| if k.contains("fit") { format!("=evil,{k}") } else { k.to_string() };
    assert_eq!(schedule_csv(&sched2, "ft", &w2), pj(WANT_CSV2).as_str().unwrap_or(""), "scheduleCsv quoting and formula guard");
    // ---- scene items: mains, texts, hydrant circle and cross, valve bow-tie, bend / tee / reducer / cap symbols
    let words = |k: &str| format!("[{k}]");
    let items = scene_items(&water, "m", 2.0, None, &words);
    near_same(&items, &pj(WANT_SCENE), 1e-9, "sceneItems");
    assert!(
        scene_items(&pj(r#"{"nodes":[],"pipes":[]}"#), "m", 1.0, None, &|k: &str| k.to_string()).as_array().is_some_and(|a| a.is_empty()),
        "no mains, no items"
    );
    let s2 = pj(SCENE2);
    let scene_words = |k: &str| format!("<{k}>");
    near_same(
        &scene_items(&s2, "m", 1.0, None, &scene_words),
        &pj(WANT_SCENE2),
        1e-9,
        "sceneItems non-pipe kind and airvalve / blowoff words",
    );
    // ---- waterNetwork and waterFromNetwork
    let flat = |x: f64, _y: f64| Some(100.0 - 0.01 * x);
    let net = water_network(&water, "m", None, Some(&flat), None);
    near_same(&net, &pj(WANT_NET), 1e-9, "waterNetwork");
    same(&water_from_network(&net, "m", None), &pj(WANT_FROMNET), "waterFromNetwork");
    let net2 = water_network(&pj(NET2), "ft", Some(5.0), Some(&|x, _y| Some(50.0 + x)), Some("Main"));
    near_same(&net2, &pj(WANT_NET2), 1e-9, "waterNetwork cover / name / zAt and null diameter");
    same(&water_from_network(&pj(FRO2), "ft", Some(2.0)), &pj(WANT_FROM2), "waterFromNetwork edge cases");
}
