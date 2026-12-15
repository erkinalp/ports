//! `quantities/methods.js` — measurement methods a project chooses (BK.42). A method is DATA, not code: a pack that says,
//! per measured quantity, the smallest opening that is deducted, how wall junctions are measured and whether reveals are
//! measured, plus how masonry is measured. Each pack names its source and review state. The shipped packs are
//! `method_packs.rs`; an office can load its own file in the same format. Host-free: no DOM, no units of its own.
//!
//! Honesty rules built into the format:
//!   - a value is used only when its field says state 'stated' and names the clause it was read from;
//!   - 'not-confirmed' / 'not-encoded' / 'not-stated' all fall back to the CadCraft default for that field, and the rule
//!     text says so for the first two;
//!   - every shipped pack has review state 'unchecked'.
//!
//!   clean_method(input) → { method | null, errors: [code] }      a wrong field is an error, never dropped silently
//!   builtin_methods() → the shipped packs (validated)             DEFAULT_METHOD 'cadcraft-default' is always first
//!   find_method(id, own) → the pack with that id among the shipped ones and `own`, or null
//!   method_rule(method, quantity, m2, mm) → { minArea, inclusive, junction, reveals, fallback, unheld } in the caller's
//!     units: m2 = how many of its area units make 1 m², mm = how many of its length units make 1 mm
//!   method_masonry(method) → { unit, wastePct | null, allowancePct, fallback, unheld }
//!   method_rule_text(method, quantity) · method_line(method) · method_masonry_text(method) (English; the JS tr callback
//!     is not carried)
//!   reveals_of({ openings, depth, rule }) → { area, length, n }
//!   TEXT   the English wording by key

use crate::jv;
use crate::method_packs;
use crate::rules;
use serde_json::{Map, Value, json};

pub const METHOD_FORMAT: &str = "cadcraft-measurement-method";
pub const METHOD_VERSION: f64 = 1.0;
pub const DEFAULT_METHOD: &str = "cadcraft-default";
pub const QUANTITIES: [&str; 4] = ["wall.side", "floor", "finish.wall", "finish.ceiling"];
pub const JUNCTION_MODES: [&str; 3] = ["centre", "overlap", "face"];
pub const FIELD_STATES: [&str; 4] = ["stated", "not-confirmed", "not-encoded", "not-stated"];
pub const MASONRY_UNITS: [&str; 3] = ["m2", "m3", "number"];
pub const VERIFY_LIMITS_ID: usize = 80;
pub const VERIFY_LIMITS_NAME: usize = 120;
pub const VERIFY_LIMITS_TEXT: usize = 300;
pub const VERIFY_LIMITS_URL: usize = 500;
pub const VERIFY_LIMITS_NOTE: usize = 1000;
pub const VERIFY_LIMITS_BYTES: usize = 60000;
pub const VERIFY_LIMITS_MIN_AREA: f64 = 1000.0;
pub const VERIFY_LIMITS_PCT: f64 = 100.0;
pub const VERIFY_LIMITS_LINEAR: f64 = 5000.0;

/// `AREA_UNITS`: how many m² one area unit is.
pub fn area_units(unit: &str) -> Option<f64> {
    match unit {
        "m2" => Some(1.0),
        "ft2" => Some(0.09290304),
        _ => None,
    }
}

/// `text(v)`: String(v ?? '') with control characters made spaces and trimmed.
fn text_of(v: Option<&Value>) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let rep: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    rep.trim().to_string()
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn is_obj(v: Option<&Value>) -> bool {
    v.is_some_and(|x| x.is_object())
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

fn id_ok(id: &str) -> bool {
    let b: Vec<char> = id.chars().collect();
    if b.is_empty() || b.len() > 80 {
        return false;
    }
    let ok0 = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    if !ok0(b[0]) {
        return false;
    }
    b[1..].iter().all(|c| ok0(*c) || *c == '.' || *c == '_' || *c == '-')
}

fn date_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[7] == b'-'
        && b[8].is_ascii_digit()
        && b[9].is_ascii_digit()
}

fn url_ok(s: &str) -> bool {
    // /^https:\/\/[^\s<>"']+$/
    if !s.starts_with("https://") || s.len() <= 8 {
        return false;
    }
    s[8..].chars().all(|c| !c.is_whitespace() && c != '<' && c != '>' && c != '"' && c != '\'')
}

struct Errs(Vec<String>);
impl Errs {
    fn push(&mut self, s: String) {
        self.0.push(s);
    }
}

/// `cleanField(raw, where, errors, read)`.
fn clean_field(
    raw: Option<&Value>,
    which: &str,
    errs: &mut Errs,
    read: &dyn Fn(&Value, &mut Map<String, Value>, &mut Errs, &str),
) -> Value {
    let Some(r) = raw.filter(|v| !v.is_null()) else {
        return json!({ "state": "not-stated", "clause": "" });
    };
    if !r.is_object() {
        errs.push(format!("{which}.state"));
        return Value::Null;
    }
    let state = r.get("state").and_then(Value::as_str).unwrap_or("");
    if !FIELD_STATES.contains(&state) {
        errs.push(format!("{which}.state"));
        return Value::Null;
    }
    let clause = text_of(r.get("clause"));
    if len16(&clause) > VERIFY_LIMITS_TEXT {
        errs.push(format!("{which}.clause"));
    }
    let mut out = Map::new();
    out.insert("state".into(), Value::from(state));
    out.insert("clause".into(), Value::from(clause.clone()));
    if state != "stated" {
        return Value::Object(out);
    }
    if clause.is_empty() {
        errs.push(format!("{which}.clause"));
    }
    read(r, &mut out, errs, which);
    Value::Object(out)
}

/// `cleanMethod(input)` → { method | null, errors: [code] }.
pub fn clean_method(input: &Value) -> Value {
    let mut errs = Errs(Vec::new());
    if !input.is_object() {
        return json!({ "method": null, "errors": ["format"] });
    }
    if input.get("format").and_then(Value::as_str) != Some(METHOD_FORMAT) {
        return json!({ "method": null, "errors": ["format"] });
    }
    if input.get("version").and_then(Value::as_f64) != Some(METHOD_VERSION) {
        return json!({ "method": null, "errors": ["version"] });
    }
    let id = text_of(input.get("id"));
    let name = text_of(input.get("name"));
    let region = text_of(input.get("region"));
    if !id_ok(&id) {
        errs.push("id".into());
    }
    if name.is_empty() || len16(&name) > VERIFY_LIMITS_NAME {
        errs.push("name".into());
    }
    if len16(&region) > VERIFY_LIMITS_NAME {
        errs.push("region".into());
    }
    let s = input.get("source").filter(|v| v.is_object());
    let source = json!({
        "title": text_of(s.and_then(|x| x.get("title"))),
        "publisher": text_of(s.and_then(|x| x.get("publisher"))),
        "edition": text_of(s.and_then(|x| x.get("edition"))),
        "url": text_of(s.and_then(|x| x.get("url"))),
        "read": text_of(s.and_then(|x| x.get("read"))),
        "note": text_of(s.and_then(|x| x.get("note"))),
    });
    if s.is_none()
        || source["title"].as_str().unwrap_or("").is_empty()
        || len16(source["title"].as_str().unwrap_or("")) > VERIFY_LIMITS_TEXT
    {
        errs.push("source.title".into());
    }
    if len16(source["publisher"].as_str().unwrap_or("")) > VERIFY_LIMITS_TEXT
        || len16(source["edition"].as_str().unwrap_or("")) > VERIFY_LIMITS_TEXT
    {
        errs.push("source.edition".into());
    }
    let url = source["url"].as_str().unwrap_or("");
    if !url.is_empty() && (len16(url) > VERIFY_LIMITS_URL || !url_ok(url)) {
        errs.push("source.url".into());
    }
    if !date_ok(source["read"].as_str().unwrap_or("")) {
        errs.push("source.read".into());
    }
    if len16(source["note"].as_str().unwrap_or("")) > VERIFY_LIMITS_NOTE {
        errs.push("source.note".into());
    }
    let r = input.get("review").filter(|v| v.is_object());
    let mut review = Map::new();
    let rs = r.and_then(|x| x.get("state"));
    let state = if rs.and_then(Value::as_str) == Some("checked") { "checked" } else { "unchecked" };
    let mut by = text_of(r.and_then(|x| x.get("by")));
    let mut date = text_of(r.and_then(|x| x.get("date")));
    if let Some(st) = rs {
        if st.as_str() != Some("checked") && st.as_str() != Some("unchecked") {
            errs.push("review.state".into());
        }
    }
    if state == "checked" && (by.is_empty() || len16(&by) > VERIFY_LIMITS_NAME || !date_ok(&date)) {
        errs.push("review.by".into());
    }
    if state == "unchecked" {
        by = String::new();
        date = String::new();
    }
    review.insert("state".into(), Value::from(state));
    review.insert("by".into(), Value::from(by));
    review.insert("date".into(), Value::from(date));
    let review = Value::Object(review);

    let mut quantities = Map::new();
    let q = input.get("quantities").filter(|v| v.is_object());
    if let Some(Value::Object(qo)) = q {
        for k in qo.keys() {
            if !QUANTITIES.contains(&k.as_str()) {
                errs.push(format!("quantities.{k}"));
            }
        }
    }
    for k in QUANTITIES {
        let raw = q.and_then(|x| x.get(k)).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
        if let Some(v) = q.and_then(|x| x.get(k)) {
            if !v.is_object() {
                errs.push(format!("quantities.{k}"));
            }
        }
        for f in raw.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() {
            let allowed = (f == "openings" || f == "junctions" || f == "reveals")
                && !(f == "junctions" && !k.contains("wall"))
                && !(f == "reveals" && k != "finish.wall");
            if !allowed {
                errs.push(format!("{k}.{f}"));
            }
        }
        let mut o = Map::new();
        let openings = clean_field(raw.get("openings"), &format!("{k}.openings"), &mut errs, &|f, out, errs, which| {
            let min = finite(f.get("minArea"));
            if !min.is_some_and(|m| (0.0..=VERIFY_LIMITS_MIN_AREA).contains(&m)) {
                errs.push(format!("{which}.minArea"));
            }
            if let Some(u) = f.get("unit") {
                if !u.as_str().is_some_and(|s| area_units(s).is_some()) {
                    errs.push(format!("{which}.unit"));
                }
            }
            if let Some(inc) = f.get("inclusive") {
                if !inc.is_boolean() {
                    errs.push(format!("{which}.inclusive"));
                }
            }
            out.insert("minArea".into(), f.get("minArea").cloned().unwrap_or(Value::Null));
            out.insert("unit".into(), Value::from(if truthy(f.get("unit")) { text_of(f.get("unit")) } else { "m2".to_string() }));
            out.insert("inclusive".into(), Value::Bool(f.get("inclusive") != Some(&Value::Bool(false))));
        });
        o.insert("openings".into(), openings);
        if k.contains("wall") {
            let junctions = clean_field(raw.get("junctions"), &format!("{k}.junctions"), &mut errs, &|f, out, errs, which| {
                let mode = f.get("mode").and_then(Value::as_str).unwrap_or("");
                if !JUNCTION_MODES.contains(&mode) {
                    errs.push(format!("{which}.mode"));
                }
                out.insert("mode".into(), f.get("mode").cloned().unwrap_or(Value::Null));
            });
            o.insert("junctions".into(), junctions);
        }
        if k == "finish.wall" {
            let reveals = clean_field(raw.get("reveals"), &format!("{k}.reveals"), &mut errs, &|f, out, errs, which| {
                if !f.get("measured").is_some_and(Value::is_boolean) {
                    errs.push(format!("{which}.measured"));
                }
                let lin = match f.get("linearUpTo") {
                    None | Some(Value::Null) => Some(0.0),
                    Some(v) => v.as_f64(),
                };
                if !lin.is_some_and(|l| l.is_finite() && (0.0..=VERIFY_LIMITS_LINEAR).contains(&l)) {
                    errs.push(format!("{which}.linearUpTo"));
                }
                let measured = f.get("measured") == Some(&Value::Bool(true));
                out.insert("measured".into(), Value::Bool(measured));
                out.insert("linearUpTo".into(), Value::from(if measured { lin.unwrap_or(0.0) } else { 0.0 }));
            });
            o.insert("reveals".into(), reveals);
        }
        quantities.insert(k.to_string(), Value::Object(o));
    }
    let m = input.get("masonry").filter(|v| v.is_object());
    if let Some(v) = input.get("masonry") {
        if !v.is_object() {
            errs.push("masonry".into());
        }
    }
    if let Some(Value::Object(mo)) = m {
        for f in mo.keys() {
            if f != "measure" && f != "waste" && f != "mortar" {
                errs.push(format!("masonry.{f}"));
            }
        }
    }
    let measure = clean_field(m.and_then(|x| x.get("measure")), "masonry.measure", &mut errs, &|f, out, errs, which| {
        let u = f.get("unit").and_then(Value::as_str).unwrap_or("");
        if !MASONRY_UNITS.contains(&u) {
            errs.push(format!("{which}.unit"));
        }
        out.insert("unit".into(), f.get("unit").cloned().unwrap_or(Value::Null));
    });
    let waste = clean_field(m.and_then(|x| x.get("waste")), "masonry.waste", &mut errs, &|f, out, errs, which| {
        let pct = finite(f.get("pct"));
        if !pct.is_some_and(|p| (0.0..=VERIFY_LIMITS_PCT).contains(&p)) {
            errs.push(format!("{which}.pct"));
        }
        out.insert("pct".into(), f.get("pct").cloned().unwrap_or(Value::Null));
    });
    let mortar = clean_field(m.and_then(|x| x.get("mortar")), "masonry.mortar", &mut errs, &|f, out, errs, which| {
        let pct = finite(f.get("allowancePct"));
        if !pct.is_some_and(|p| (0.0..=VERIFY_LIMITS_PCT).contains(&p)) {
            errs.push(format!("{which}.allowancePct"));
        }
        out.insert("allowancePct".into(), f.get("allowancePct").cloned().unwrap_or(Value::Null));
    });
    let masonry = json!({ "measure": measure, "waste": waste, "mortar": mortar });
    let mut uniq: Vec<String> = Vec::new();
    for e in errs.0 {
        if !uniq.contains(&e) {
            uniq.push(e);
        }
    }
    if !uniq.is_empty() {
        return json!({ "method": Value::Null, "errors": uniq });
    }
    let method = json!({
        "format": METHOD_FORMAT,
        "version": METHOD_VERSION,
        "id": id,
        "name": name,
        "region": region,
        "source": source,
        "review": review,
        "quantities": quantities,
        "masonry": masonry,
    });
    json!({ "method": method, "errors": [] })
}

/// `readMethodFile(text)` → { method | null, errors }.
pub fn read_method_file(text_in: &Value) -> Value {
    let s = text_of(Some(text_in));
    if len16(&s) > VERIFY_LIMITS_BYTES {
        return json!({ "method": Value::Null, "errors": ["size"] });
    }
    let Ok(raw) = serde_json::from_str::<Value>(&s) else {
        return json!({ "method": Value::Null, "errors": ["json"] });
    };
    let r = clean_method(&raw);
    if let Some(mid) = r.get("method").filter(|m| m.is_object()).and_then(|m| m.get("id")).and_then(Value::as_str) {
        if builtin_methods().iter().any(|m| m.get("id").and_then(Value::as_str) == Some(mid)) {
            return json!({ "method": Value::Null, "errors": ["id.taken"] });
        }
    }
    r
}

/// `builtinMethods()`: the shipped packs (validated), the default first.
pub fn builtin_methods() -> Vec<Value> {
    let mut v: Vec<Value> =
        method_packs::packs().iter().filter_map(|p| clean_method(p).get("method").cloned()).filter(|m| m.is_object()).collect();
    v.sort_by_key(|m| if m.get("id").and_then(Value::as_str) == Some(DEFAULT_METHOD) { 0 } else { 1 });
    v
}

/// `defaultMethod()`.
pub fn default_method() -> Value {
    builtin_methods().into_iter().find(|m| m.get("id").and_then(Value::as_str) == Some(DEFAULT_METHOD)).unwrap_or(Value::Null)
}

/// `findMethod(id, own)`.
pub fn find_method(id: &str, own: Option<&Value>) -> Value {
    if let Some(m) = builtin_methods().into_iter().find(|m| m.get("id").and_then(Value::as_str) == Some(id)) {
        return m;
    }
    if let Some(list) = own {
        if let Some(m) = list
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .find(|m| m.is_object() && m.get("id").and_then(Value::as_str) == Some(id))
        {
            return m;
        }
    }
    Value::Null
}

/// `isDefault(method)`.
pub fn is_default(method: &Value) -> bool {
    if !truthy(Some(method)) {
        return true;
    }
    method.get("id").and_then(Value::as_str) == Some(DEFAULT_METHOD)
}

/// One quantity's rule under a method, in the caller's units.
pub fn method_rule(method: &Value, quantity: &str, m2: f64, mm: f64) -> Value {
    let q = method.get("quantities").and_then(|x| x.get(quantity)).cloned().unwrap_or_else(|| json!({}));
    let mut fallback: Vec<String> = Vec::new();
    let mut unheld: Vec<String> = Vec::new();
    let used = |f: Option<&Value>, name: &str, fallback: &mut Vec<String>, unheld: &mut Vec<String>| -> Value {
        let state = f.and_then(|x| x.get("state")).and_then(Value::as_str);
        match state {
            Some("stated") => f.cloned().unwrap_or(Value::Null),
            Some("not-confirmed") => {
                fallback.push(name.to_string());
                Value::Null
            }
            Some("not-encoded") => {
                unheld.push(name.to_string());
                Value::Null
            }
            _ => Value::Null,
        }
    };
    let op = used(q.get("openings"), "openings", &mut fallback, &mut unheld);
    let jn = if quantity.contains("wall") { used(q.get("junctions"), "junctions", &mut fallback, &mut unheld) } else { Value::Null };
    let rv = if quantity == "finish.wall" { used(q.get("reveals"), "reveals", &mut fallback, &mut unheld) } else { Value::Null };
    let opst = op.is_object();
    let min_area = if opst {
        let u = op.get("unit").and_then(Value::as_str).unwrap_or("");
        let conv = area_units(u).unwrap_or(f64::NAN);
        let mine = op.get("minArea").and_then(Value::as_f64).unwrap_or(f64::NAN);
        mine * conv * m2
    } else {
        0.0
    };
    let inclusive = if opst { op.get("inclusive") != Some(&Value::Bool(false)) } else { true };
    let junction = if jn.is_object() { jn.get("mode").cloned().unwrap_or(Value::Null) } else { Value::from("centre") };
    let rv_measured = rv.is_object() && rv.get("measured") == Some(&Value::Bool(true));
    let linear = if rv_measured { rv.get("linearUpTo").and_then(Value::as_f64).unwrap_or(0.0) * mm } else { 0.0 };
    json!({
        "minArea": min_area,
        "inclusive": inclusive,
        "junction": junction,
        "reveals": { "measured": rv_measured, "linearUpTo": linear },
        "fallback": fallback,
        "unheld": unheld,
    })
}

/// `methodMasonry(method)`.
pub fn method_masonry(method: &Value) -> Value {
    let m = method.get("masonry").cloned().unwrap_or_else(|| json!({}));
    let mut fallback: Vec<String> = Vec::new();
    let mut unheld: Vec<String> = Vec::new();
    for k in ["measure", "waste", "mortar"] {
        let st = m.get(k).and_then(|x| x.get("state")).and_then(Value::as_str);
        if st == Some("not-confirmed") {
            fallback.push(k.to_string());
        }
        if st == Some("not-encoded") {
            unheld.push(k.to_string());
        }
    }
    let stated = |k: &str| m.get(k).and_then(|x| x.get("state")).and_then(Value::as_str) == Some("stated");
    let unit =
        if stated("measure") { m.get("measure").and_then(|x| x.get("unit")).cloned().unwrap_or(Value::Null) } else { Value::from("m2") };
    let waste = if stated("waste") { m.get("waste").and_then(|x| x.get("pct")).cloned().unwrap_or(Value::Null) } else { Value::Null };
    let allowance =
        if stated("mortar") { m.get("mortar").and_then(|x| x.get("allowancePct")).cloned().unwrap_or(Value::Null) } else { Value::from(0) };
    json!({ "unit": unit, "wastePct": waste, "allowancePct": allowance, "fallback": fallback, "unheld": unheld })
}

/// `revealsOf({ openings, depth, rule })`: the reveals of the openings a finish is deducted for.
pub fn reveals_of(opts: &Value) -> Value {
    let mut out = (0.0f64, 0.0f64, 0.0f64);
    let rule = opts.get("rule").cloned().unwrap_or(Value::Null);
    let measured = rule.get("reveals").and_then(|r| r.get("measured")).is_some_and(|v| jv::truthy(Some(v)));
    let depth = opts.get("depth").and_then(Value::as_f64).unwrap_or(0.0);
    if !measured || !(depth > 0.0) {
        return json!({ "area": 0, "length": 0, "n": 0 });
    }
    let lin_up = rule.get("reveals").and_then(|r| r.get("linearUpTo")).and_then(Value::as_f64).unwrap_or(0.0);
    for o in opts.get("openings").and_then(Value::as_array).cloned().unwrap_or_default() {
        let w = o.get("width").and_then(Value::as_f64).unwrap_or(0.0);
        let h = o.get("height").and_then(Value::as_f64).unwrap_or(0.0);
        if !(w > 0.0) || !(h > 0.0) {
            continue;
        }
        if !rules::deducts(w * h, &rule) {
            continue;
        }
        let girth = 2.0 * h + if o.get("kind").and_then(Value::as_str) == Some("window") { 2.0 } else { 1.0 } * w;
        out.2 += 1.0;
        if lin_up > 0.0 && depth <= lin_up {
            out.1 += girth;
        } else {
            out.0 += girth * depth;
        }
    }
    json!({ "area": out.0, "length": out.1, "n": out.2 })
}

/// `TEXT`: the English wording by key.
pub fn text() -> Value {
    let pairs: &[(&str, &str)] = &[
        ("line", "Measurement method: {name}."),
        ("line.source", "Source: {source}; read {read}."),
        ("line.own", "Loaded from an office file."),
        ("review.unchecked", "Unchecked by a quantity surveyor."),
        ("review.checked", "The file says it was checked by {by} on {date}."),
        (
            "gross.wall.side",
            "the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base).",
        ),
        (
            "junction.overlap",
            "Where a wall ends against the run of another wall, its length is measured to the face of that wall; of two walls that cross, the thinner one loses the thickness of the other; corners are measured on the center lines.",
        ),
        (
            "junction.face",
            "Every wall end that meets another wall is measured to the near face of that wall, and each of two walls that cross loses the thickness of the other.",
        ),
        ("gross.floor", "the area inside the outline of the floor."),
        (
            "gross.finish.wall",
            "for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area.",
        ),
        ("gross.finish.ceiling", "the area inside the outline of the ceiling."),
        ("ded.wall.all", "every door, window and other opening in the wall, its width times its height, each opening once."),
        (
            "ded.wall.min",
            "each door, window and other opening larger than {area}, its width times its height, once. An opening of {area} or less is not deducted.",
        ),
        (
            "ded.wall.under",
            "each door, window and other opening of {area} or more, its width times its height, once. An opening smaller than {area} is not deducted.",
        ),
        ("ded.outline.all", "every opening and cut-out inside that outline, each once."),
        (
            "ded.outline.min",
            "each opening and cut-out larger than {area} inside that outline, once. One of {area} or less is not deducted.",
        ),
        (
            "ded.outline.under",
            "each opening and cut-out of {area} or more inside that outline, once. One smaller than {area} is not deducted.",
        ),
        ("ded.finish.all", "the same openings as the wall, each once per face."),
        ("ded.finish.min", "each opening in the wall larger than {area}, once per face. An opening of {area} or less is not deducted."),
        ("ded.finish.under", "each opening in the wall of {area} or more, once per face. An opening smaller than {area} is not deducted."),
        ("reveals.none", "Reveals (the returns of the finish into the openings) are not measured."),
        (
            "reveals.area",
            "Reveals (the returns of the finish into each deducted opening: both jambs and the head, and the sill of a window) are measured as an area, their girth times their depth. The depth is taken as half the thickness of the wall.",
        ),
        (
            "reveals.linear",
            "Reveals (the returns of the finish into each deducted opening: both jambs and the head, and the sill of a window) are measured by their girth: as a length when no deeper than {width} mm, as an area (girth times depth) when deeper. The depth is taken as half the thickness of the wall.",
        ),
        ("rule", "Gross: {gross} Deductions: {deductions} Net: gross less deductions, never below zero."),
        ("clauses", "Read from: {clauses}."),
        ("fallback", "Not confirmed from the source, so the CadCraft default is used for: {fields}."),
        ("unheld", "The source has a rule that this method file cannot hold yet, so the CadCraft default is used for: {fields}."),
        ("field.openings", "the smallest opening deducted"),
        ("field.junctions", "how wall junctions are measured"),
        ("field.reveals", "reveals"),
        ("field.measure", "how masonry is measured"),
        ("field.waste", "waste on bricks or blocks"),
        ("field.mortar", "a mortar allowance"),
        ("unit.m2", "{n} m²"),
        ("unit.ft2", "{n} ft²"),
        ("masonry.measure.m2", "The method measures masonry by area, stating the thickness ({clause})."),
        ("masonry.measure.m3", "The method measures masonry by volume ({clause})."),
        ("masonry.measure.number", "The method measures masonry by the number of units ({clause})."),
        ("masonry.waste", "Waste on units from the method: {pct}% ({clause}), used where the wall type has none of its own."),
        ("masonry.waste.none", "The method states no waste on units: 0% is used unless the wall type has its own."),
        ("masonry.mortar", "Mortar allowance from the method: {pct}% ({clause})."),
        ("masonry.mortar.none", "The method states no mortar allowance: none is added."),
        (
            "masonry.count",
            "The numbers of units and the mortar volume are worked out by CadCraft from the unit size and the joint; they are not part of the measurement method.",
        ),
    ];
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_string(), Value::from(*v));
    }
    Value::Object(m)
}
fn t_of(key: &str) -> String {
    text().get(key).and_then(Value::as_str).unwrap_or(key).to_string()
}

/// `fill(s, params)`: replace {name} by the param (an unknown name stays as written).
fn fill(s: &str, params: &[(&str, String)]) -> String {
    let mut out = String::new();
    let ch: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < ch.len() {
        if ch[i] == '{' {
            if let Some(close) = (i + 1..ch.len()).find(|&j| ch[j] == '}') {
                let name: String = ch[i + 1..close].iter().collect();
                if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.is_empty() {
                    if let Some((_, v)) = params.iter().find(|(k, _)| *k == name) {
                        out.push_str(v);
                        i = close + 1;
                        continue;
                    }
                }
            }
        }
        out.push(ch[i]);
        i += 1;
    }
    out
}

fn trim0(n: f64) -> String {
    cc_m3d::js::num_str(cc_m3d::js::round(n * 1000.0) / 1000.0)
}

/// `methodLine(method)`: "Measurement method: … Source: … Unchecked …".
pub fn method_line(method: &Value) -> String {
    let m = if truthy(Some(method)) { method.clone() } else { default_method() };
    let g = |k: &str| m.get(k).cloned().unwrap_or(Value::Null);
    let src_parts: Vec<String> = ["title", "edition", "publisher"]
        .iter()
        .map(|k| g("source").get(*k).map(|v| text_of(Some(v))).unwrap_or_default())
        .filter(|s| !s.is_empty())
        .collect();
    let src = src_parts.join(", ");
    let id = m.get("id").and_then(Value::as_str).unwrap_or("");
    let name = text_of(m.get("name"));
    let mut parts = vec![fill(&t_of("line"), &[("name", name)])];
    if id != DEFAULT_METHOD {
        let readv = g("source").get("read").map(|v| text_of(Some(v))).unwrap_or_default();
        parts.push(fill(&t_of("line.source"), &[("source", src), ("read", readv)]));
    }
    if id != DEFAULT_METHOD && !builtin_methods().iter().any(|b| b.get("id").and_then(Value::as_str) == Some(id)) {
        parts.push(t_of("line.own"));
    }
    if id != DEFAULT_METHOD {
        let checked = g("review").get("state").and_then(Value::as_str) == Some("checked");
        if checked {
            parts
                .push(fill(&t_of("review.checked"), &[("by", text_of(g("review").get("by"))), ("date", text_of(g("review").get("date")))]));
        } else {
            parts.push(t_of("review.unchecked"));
        }
    }
    parts.join(" ")
}

/// The rule of one quantity under a method, as one text (the default method's text is rules.rs RULES, word for word).
pub fn method_rule_text(method: &Value, quantity: &str) -> String {
    if !QUANTITIES.contains(&quantity) {
        return String::new();
    }
    if is_default(method) {
        return rules::rules().get(quantity).and_then(|r| r.get("text")).and_then(Value::as_str).unwrap_or("").to_string();
    }
    let q = method.get("quantities").and_then(|x| x.get(quantity)).cloned().unwrap_or_else(|| json!({}));
    let rule = method_rule(method, quantity, 1.0, 1.0);
    let op = q
        .get("openings")
        .filter(|o| {
            o.get("state").and_then(Value::as_str) == Some("stated") && o.get("minArea").and_then(Value::as_f64).is_some_and(|a| a > 0.0)
        })
        .cloned()
        .unwrap_or(Value::Null);
    let has_op = op.is_object();
    let area = if has_op {
        let unit = op.get("unit").and_then(Value::as_str).unwrap_or("m2");
        fill(&t_of(&format!("unit.{unit}")), &[("n", trim0(op.get("minArea").and_then(Value::as_f64).unwrap_or(0.0)))])
    } else {
        String::new()
    };
    let fam = if quantity == "wall.side" {
        "wall"
    } else if quantity == "finish.wall" {
        "finish"
    } else {
        "outline"
    };
    let junction = rule.get("junction").and_then(Value::as_str).unwrap_or("centre");
    let mut gross = t_of(&format!("gross.{quantity}"));
    if junction != "centre" {
        gross = format!("{} {}", gross, t_of(&format!("junction.{junction}")));
    }
    let ded_key = if has_op {
        let inc = op.get("inclusive") != Some(&Value::Bool(false));
        format!("ded.{fam}.{}", if inc { "min" } else { "under" })
    } else {
        format!("ded.{fam}.all")
    };
    let ded = fill(&t_of(&ded_key), &[("area", area)]);
    let mut parts = vec![fill(&t_of("rule"), &[("gross", gross), ("deductions", ded)])];
    if quantity == "finish.wall" {
        let measured = rule.get("reveals").and_then(|r| r.get("measured")).is_some_and(|v| jv::truthy(Some(v)));
        if measured {
            let lin = q.get("reveals").and_then(|r| r.get("linearUpTo")).and_then(Value::as_f64).unwrap_or(0.0);
            if lin > 0.0 {
                parts.push(fill(&t_of("reveals.linear"), &[("width", trim0(lin))]));
            } else {
                parts.push(t_of("reveals.area"));
            }
        } else {
            parts.push(t_of("reveals.none"));
        }
    }
    let mut clauses: Vec<String> = Vec::new();
    for f in ["openings", "junctions", "reveals"] {
        if q.get(f).and_then(|x| x.get("state")).and_then(Value::as_str) == Some("stated") {
            let c = text_of(q.get(f).and_then(|x| x.get("clause")));
            if !c.is_empty() && !clauses.contains(&c) {
                clauses.push(c);
            }
        }
    }
    if !clauses.is_empty() {
        parts.push(fill(&t_of("clauses"), &[("clauses", clauses.join("; "))]));
    }
    let fields_of = |arr: Option<&Value>| -> String {
        arr.and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|f| t_of(&format!("field.{}", f.as_str().unwrap_or(""))))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if rule.get("fallback").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        parts.push(fill(&t_of("fallback"), &[("fields", fields_of(rule.get("fallback")))]));
    }
    if rule.get("unheld").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        parts.push(fill(&t_of("unheld"), &[("fields", fields_of(rule.get("unheld")))]));
    }
    parts.join(" ")
}

/// What the method says about masonry, as one text.
pub fn method_masonry_text(method: &Value) -> String {
    if is_default(method) {
        return t_of("masonry.count");
    }
    let m = method.get("masonry").cloned().unwrap_or_else(|| json!({}));
    let r = method_masonry(method);
    let state = |k: &str| m.get(k).and_then(|x| x.get("state")).and_then(Value::as_str) == Some("stated");
    let mut parts: Vec<String> = Vec::new();
    if state("measure") {
        let unit = m.get("measure").and_then(|x| x.get("unit")).and_then(Value::as_str).unwrap_or("m2");
        parts.push(fill(&t_of(&format!("masonry.measure.{unit}")), &[("clause", text_of(m.get("measure").and_then(|x| x.get("clause"))))]));
    }
    if state("waste") {
        parts.push(fill(
            &t_of("masonry.waste"),
            &[
                ("pct", trim0(m.get("waste").and_then(|x| x.get("pct")).and_then(Value::as_f64).unwrap_or(0.0))),
                ("clause", text_of(m.get("waste").and_then(|x| x.get("clause")))),
            ],
        ));
    } else {
        parts.push(t_of("masonry.waste.none"));
    }
    if state("mortar") {
        parts.push(fill(
            &t_of("masonry.mortar"),
            &[
                ("pct", trim0(m.get("mortar").and_then(|x| x.get("allowancePct")).and_then(Value::as_f64).unwrap_or(0.0))),
                ("clause", text_of(m.get("mortar").and_then(|x| x.get("clause")))),
            ],
        ));
    } else {
        parts.push(t_of("masonry.mortar.none"));
    }
    let fields_of = |arr: Option<&Value>| -> String {
        arr.and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|f| t_of(&format!("field.{}", f.as_str().unwrap_or(""))))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if r.get("fallback").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        parts.push(fill(&t_of("fallback"), &[("fields", fields_of(r.get("fallback")))]));
    }
    if r.get("unheld").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        parts.push(fill(&t_of("unheld"), &[("fields", fields_of(r.get("unheld")))]));
    }
    parts.push(t_of("masonry.count"));
    parts.join(" ")
}
