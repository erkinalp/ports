//! ifc-civil-corridors.js (0.16.0) against the 0.16.0 JS function run under Node
//! (`fixtures/ifc_civil_corridors/oracle.json` holds the oracle's output for `scenario.json`): `writeIfcCorridors`
//! over surfaces, roads (parts, courses, cut / fill), railways (rails, sleepers, ballast, sub-ballast, cut / fill) and
//! pads (top, earthworks, retaining walls) in IFC4X3, IFC4 and IFC4X3 without existing ground.
//!
//! The JS function is one of `writeCivilIfc`'s per-feature writers and every entity it writes goes through the
//! context of `writeCivilIfc`; the oracle runs the reference function with a recording context (the shared STEP
//! writer, the schema-aware attribute order and the pset / element / body helpers are the `ifc-civil` slice) and this
//! test runs the port with the same recording context, comparing every call the function makes into the context
//! (root / w.ent classes, tags and attributes; pset and qto rows; the element spec; each body mesh; shape; place;
//! containment; the containment map, the site children and the final counts).

use std::collections::HashMap;

use cc_civil::ifc_civil_corridors::*;
use cc_civil::ifc_civil_model::{Mesh, mesh_area as raw_mesh_area};
use cc_civil::js::{fin, number, to_js_string, truthy};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn scenario() -> Value {
    serde_json::from_str(include_str!("fixtures/ifc_civil_corridors/scenario.json")).expect("scenario fixture")
}
fn oracle() -> Value {
    serde_json::from_str(include_str!("fixtures/ifc_civil_corridors/oracle.json")).expect("oracle fixture")
}

fn num_json(x: f64) -> Value {
    if x.is_finite() { json!(x) } else { Value::Null }
}

fn attr_json(a: &Attr) -> Value {
    match a {
        Attr::Null => Value::Null,
        Attr::Id(s) => json!(s),
        Attr::Raw(s) => json!(s),
    }
}

fn attrs_json(attrs: &[(&str, Attr)]) -> Value {
    Value::Array(attrs.iter().map(|(k, v)| json!([k, attr_json(v)])).collect())
}

fn prop_val(v: &PropVal) -> Value {
    match v {
        PropVal::Null => Value::Null,
        PropVal::Num(x) => num_json(*x),
        PropVal::Str(s) => json!(s),
        PropVal::Bool(b) => json!(b),
    }
}

fn mesh_sig(m: &Mesh) -> Value {
    json!({
        "pos": m.pos.iter().map(|v| json!(real(*v, 6))).collect::<Vec<Value>>(),
        "idx": m.idx.iter().map(|i| json!(i)).collect::<Vec<Value>>(),
        "closed": m.closed,
    })
}

/// The recording writer context: the same ids and event records as the Node harness in the fixture generator.
struct Rec {
    x4: bool,
    origin: (f64, f64, f64),
    um: f64,
    al_map: HashMap<String, String>,
    events: Vec<Value>,
    counts: [f64; 8],
    contain: Vec<(Id, Vec<Id>)>,
    site_kids: Vec<Id>,
    class_of: HashMap<Id, String>,
    wseq: usize,
    bseq: usize,
    sseq: usize,
}

impl Rec {
    fn new(x4: bool, origin: (f64, f64, f64), um: f64, al_map: HashMap<String, String>) -> Rec {
        Rec {
            x4,
            origin,
            um,
            al_map,
            events: Vec::new(),
            counts: [0.0; 8],
            contain: Vec::new(),
            site_kids: Vec::new(),
            class_of: HashMap::new(),
            wseq: 0,
            bseq: 0,
            sseq: 0,
        }
    }
}

impl CivilIfcCtx for Rec {
    fn x4(&self) -> bool {
        self.x4
    }
    fn lx(&self, x: f64) -> f64 {
        x - self.origin.0
    }
    fn ly(&self, y: f64) -> f64 {
        y - self.origin.1
    }
    fn lz(&self, z: f64) -> f64 {
        z - self.origin.2
    }
    fn um(&self) -> f64 {
        self.um
    }
    fn m2(&self, a: f64) -> f64 {
        a * self.um * self.um
    }
    fn mesh_area(&self, mesh: &Mesh) -> f64 {
        raw_mesh_area(mesh) * self.um * self.um
    }
    fn o3(&mut self) -> Id {
        format!("PT({},{},{})", real(0.0, 6), real(0.0, 6), real(0.0, 6))
    }
    fn ax2d0(&mut self) -> Id {
        "AX2D0".into()
    }
    fn c_body(&mut self) -> Id {
        "CBODY".into()
    }
    fn site_lp(&mut self) -> Id {
        "LP:SITE".into()
    }
    fn site(&mut self) -> Id {
        "SITE".into()
    }
    fn site_kids_push(&mut self, el: Id) {
        self.events.push(json!(["site_kids_push", el]));
        self.site_kids.push(el);
    }
    fn put(&mut self, container: Id, el: Id) {
        self.events.push(json!(["put", container, el]));
        if let Some((_, list)) = self.contain.iter_mut().find(|(k, _)| k == &container) {
            list.push(el);
        } else {
            self.contain.push((container, vec![el]));
        }
    }
    fn contain_set(&mut self, container: Id, items: Vec<Id>) {
        self.events.push(json!(["contain_set", container, items]));
        if let Some((_, list)) = self.contain.iter_mut().find(|(k, _)| k == &container) {
            *list = items;
        } else {
            self.contain.push((container, items));
        }
    }
    fn root(&mut self, cls: &str, tag: &str, attrs: &[(&str, Attr)]) -> Id {
        self.events.push(json!(["root", cls, tag, attrs_json(attrs)]));
        format!("R:{}", tag)
    }
    fn w_ent(&mut self, cls: &str, attrs: &[(&str, Attr)]) -> Id {
        self.wseq += 1;
        self.events.push(json!(["w_ent", cls, attrs_json(attrs)]));
        format!("W:{}", self.wseq)
    }
    fn w_pt(&mut self, p: &[f64]) -> Id {
        self.events.push(json!(["w_pt", p.iter().map(|v| num_json(*v)).collect::<Vec<Value>>()]));
        format!("PT({})", p.iter().map(|v| real(*v, 6)).collect::<Vec<_>>().join(","))
    }
    fn w_dir(&mut self, d: &[f64]) -> Id {
        self.events.push(json!(["w_dir", d.iter().map(|v| num_json(*v)).collect::<Vec<Value>>()]));
        format!("DIR({})", d.iter().map(|v| real(*v, 12)).collect::<Vec<_>>().join(","))
    }
    fn pset(&mut self, objs: &[Id], name: &str, props: &[Prop], tag: &str) {
        let rows: Vec<Value> = props.iter().map(|p| json!([p.name, prop_val(&p.value), p.kind])).collect();
        self.events.push(json!(["pset", objs, name, rows, tag]));
    }
    fn qto(&mut self, objs: &[Id], name: &str, qs: &[Qty], tag: &str) {
        let rows: Vec<Value> = qs.iter().map(|q| json!([q.key, q.kind, num_json(q.value)])).collect();
        self.events.push(json!(["qto", objs, name, rows, tag]));
    }
    fn element(&mut self, spec: ElementSpec) -> Id {
        let extra = Value::Array(spec.extra.iter().map(|(k, v)| json!([k, attr_json(v)])).collect());
        let rep = spec.rep.clone().map_or(Value::Null, |s| json!(s));
        let at = spec.at.clone().map_or(Value::Null, |s| json!(s));
        let event = json!([
            "element",
            {
                "cls": spec.cls, "pre": spec.pre, "name": spec.name, "label": spec.label, "tag": spec.tag,
                "rep": rep, "at": at, "extra": extra,
            }
        ]);
        self.events.push(event);
        let id = format!("E:{}", spec.tag);
        let cls = if self.x4 { spec.cls } else { "IfcCivilElement".to_string() };
        self.class_of.insert(id.clone(), cls);
        id
    }
    fn body(&mut self, mesh: &Mesh, tin: bool) -> Id {
        self.events.push(json!(["body", {"tin": tin, "mesh": mesh_sig(mesh)}]));
        self.bseq += 1;
        format!("B:{}", self.bseq)
    }
    fn shape(&mut self, reps: &[ShapeRep]) -> Id {
        let list: Vec<Value> =
            reps.iter().map(|r| json!({"context": r.context, "ident": r.ident, "type": r.ty, "items": r.items})).collect();
        self.events.push(json!(["shape", list]));
        self.sseq += 1;
        format!("S:{}", self.sseq)
    }
    fn place(&mut self, rel: Option<Id>) -> Id {
        let r = rel.clone().map_or(Value::Null, |s| json!(s));
        self.events.push(json!(["place", r, Value::Null]));
        format!("PL:{}", rel.as_deref().unwrap_or("null"))
    }
    fn is_cut(&mut self, el: &Id) -> bool {
        let v = self.class_of.get(el).is_some_and(|c| c == "IfcEarthworksCut");
        self.events.push(json!(["is_cut", el, v]));
        v
    }
    fn design_props(&mut self, design: Option<&Value>) -> Vec<Prop> {
        let Some(d) = design.filter(|v| truthy(Some(*v))) else {
            return Vec::new();
        };
        let speed = fin(d.get("speed"));
        let unit = d.get("unit");
        let unit_txt = unit.map(|v| to_js_string(v));
        vec![
            Prop {
                name: "DesignSpeed".into(),
                value: match (speed, &unit_txt) {
                    (Some(s), Some(u)) => PropVal::Str(format!("{} {}", cc_civil::js::num_to_string(s), u)),
                    _ => PropVal::Null,
                },
                kind: "label",
            },
            Prop { name: "DesignSpeedValue".into(), value: speed.map_or(PropVal::Null, PropVal::Num), kind: "real" },
            Prop { name: "DesignSpeedUnit".into(), value: unit_txt.map_or(PropVal::Null, PropVal::Str), kind: "label" },
            Prop {
                name: "DesignClass".into(),
                value: match d.get("cls").filter(|v| truthy(Some(*v))) {
                    Some(v) => PropVal::Str(to_js_string(v)),
                    None => PropVal::Null,
                },
                kind: "label",
            },
        ]
    }
    fn al_out(&mut self, alignment: &str) -> Option<Id> {
        let found = self.al_map.get(alignment).cloned();
        self.events.push(json!(["al_out", alignment, found.clone().map_or(Value::Null, |s| json!(s))]));
        found
    }
    fn mps(&self, unit: &str) -> f64 {
        match unit {
            "km/h" => 1.0 / 3.6,
            "mph" => 0.44704,
            _ => f64::NAN,
        }
    }
    fn count(&mut self, what: Count) {
        self.counts[what as usize] += 1.0;
    }
}

fn run_case(name: &str) {
    let sc = scenario();
    let cases = sc.get("cases").and_then(Value::as_array).expect("cases");
    let cs = cases.iter().find(|c| c.get("name").and_then(Value::as_str) == Some(name)).unwrap_or_else(|| panic!("case {name}"));
    let x4 = cs.get("x4").and_then(Value::as_bool).unwrap_or(false);
    let origin = cs.get("origin");
    let ox = number(origin.and_then(|o| o.get("x")));
    let oy = number(origin.and_then(|o| o.get("y")));
    let oz = number(origin.and_then(|o| o.get("z")));
    let um = number(cs.get("um"));
    let mut al_map = HashMap::new();
    if let Some(m) = cs.get("alignments").and_then(Value::as_object) {
        for (k, v) in m {
            al_map.insert(k.clone(), to_js_string(v));
        }
    }
    let model = cs.get("model").expect("model");
    let mut rec = Rec::new(x4, (ox, oy, oz), um, al_map);
    write_ifc_corridors(&mut rec, model);

    let got = json!({
        "name": name,
        "events": rec.events,
        "counts": {
            "surfaces": rec.counts[Count::Surfaces as usize],
            "earthworks": rec.counts[Count::Earthworks as usize],
            "courses": rec.counts[Count::Courses as usize],
            "roadParts": rec.counts[Count::RoadParts as usize],
            "roads": rec.counts[Count::Roads as usize],
            "railways": rec.counts[Count::Railways as usize],
            "pads": rec.counts[Count::Pads as usize],
            "walls": rec.counts[Count::Walls as usize],
        },
        "contain": rec.contain.iter().map(|(k, v)| json!([k, v])).collect::<Vec<Value>>(),
        "siteKids": rec.site_kids,
    });

    let oracle = oracle();
    let want = oracle
        .get("cases")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|c| c.get("name").and_then(Value::as_str) == Some(name)))
        .unwrap_or_else(|| panic!("oracle case {name}"));

    let ge = got.get("events").and_then(Value::as_array).expect("got events");
    let we = want.get("events").and_then(Value::as_array).expect("want events");
    for (i, (g, w)) in ge.iter().zip(we.iter()).enumerate() {
        assert_eq!(js_stringify(g), js_stringify(w), "{name}: event {i} differs");
    }
    assert_eq!(ge.len(), we.len(), "{name}: event count");
    for key in ["counts", "contain", "siteKids"] {
        assert_eq!(
            js_stringify(got.get(key).unwrap_or(&Value::Null)),
            js_stringify(want.get(key).unwrap_or(&Value::Null)),
            "{name}: {key}"
        );
    }
}

#[test]
fn ifc4x3_corridors() {
    run_case("ifc4x3");
}

#[test]
fn ifc4_corridors() {
    run_case("ifc4");
}

#[test]
fn ifc4x3_without_existing_ground() {
    run_case("ifc4x3_no_eg");
}
