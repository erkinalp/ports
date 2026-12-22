//! print-lists.js — printers and materials of the print settings. The whole module: the constants, `cleanPrinter`,
//! `cleanMaterial`, `cleanLists`, the lists file (`listsFileText`, `readListsFile`), `loadLists` / `saveLists` (through a
//! storage callback: getItem / setItem, a false return or no storage standing for a thrown error), `cleanChoice`,
//! `choiceNozzle`, `keepChoice`, `choiceState`, `updateChoice`, `effectiveBed`, `bodyMaterial`, `bodyOwnMaterial`,
//! `groupByMaterial`, `massAndCost`, `fitsBed`, `weights`, `migrateBed` and the list edits (`addEntry`, `changeEntry`,
//! `removeEntry`).

use crate::js;
use crate::jv;
use serde_json::Value;

pub const MAX: usize = 200;
pub const KINDS: [&str; 8] = ["PLA", "PETG", "ABS", "ASA", "TPU", "nylon", "resin", "other"];

fn clean_s(v: Option<&Value>) -> String {
    let raw = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js::str_of(Some(x)),
    };
    let mapped: String = raw.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(&js::trim(&mapped), 60)
}

fn num(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `cleanPrinter(e)`: an untrusted printer entry → the cleaned entry, or null.
pub fn clean_printer(e: Option<&Value>) -> Value {
    let Some(e) = e.filter(|e| e.is_object()) else { return Value::Null };
    let name = clean_s(e.get("name"));
    let bed_ok =
        e.get("bed").and_then(Value::as_array).is_some_and(|b| b.len() == 3 && b.iter().all(|n| num(Some(n), 10.0, 5000.0).is_some()));
    if name.is_empty() || !bed_ok {
        return Value::Null;
    }
    let kind = if e.get("kind").and_then(Value::as_str) == Some("resin") { "resin" } else { "filament" };
    let filtered: Vec<Value> = jv::arr(e.get("nozzles")).iter().filter(|n| num(Some(n), 0.1, 2.0).is_some()).take(8).cloned().collect();
    let mut nozzles: Vec<Value> = Vec::new();
    for n in filtered {
        let x = n.as_f64().unwrap_or(f64::NAN);
        if !nozzles.iter().any(|y| y.as_f64() == Some(x)) {
            nozzles.push(n);
        }
    }
    let def: Option<Value> = match e.get("nozzle").filter(|n| n.is_number()) {
        Some(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if nozzles.iter().any(|y| y.as_f64() == Some(x)) { Some(n.clone()) } else { nozzles.first().cloned() }
        }
        None => nozzles.first().cloned(),
    };
    let mut o = jv::obj(vec![
        ("name", name.into()),
        ("bed", Value::Array(jv::arr(e.get("bed")).to_vec())),
        ("shape", if e.get("shape").and_then(Value::as_str) == Some("round") { "round" } else { "rect" }.into()),
        ("origin", if e.get("origin").and_then(Value::as_str) == Some("centre") { "centre" } else { "frontleft" }.into()),
        ("nozzles", Value::Array(nozzles)),
    ]);
    if let Some(d) = def {
        jv::set(&mut o, "nozzle", d);
    }
    jv::set(&mut o, "kind", kind.into());
    o
}

/// `cleanMaterial(e)`: an untrusted material entry → the cleaned entry, or null.
pub fn clean_material(e: Option<&Value>) -> Value {
    let Some(e) = e.filter(|e| e.is_object()) else { return Value::Null };
    let name = clean_s(e.get("name"));
    let Some(density) = num(e.get("density"), 100.0, 30000.0) else { return Value::Null };
    if name.is_empty() {
        return Value::Null;
    }
    let kind = e.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).unwrap_or("other");
    let pick = |k: &str, lo: f64, hi: f64, default: Value| -> Value {
        if num(e.get(k), lo, hi).is_some() { e.get(k).cloned().unwrap_or(default) } else { default }
    };
    jv::obj(vec![
        ("name", name.into()),
        ("kind", kind.into()),
        ("density", e.get("density").cloned().unwrap_or_else(|| jv::num(density))),
        ("price", pick("price", 0.0, 100000.0, jv::unum(0))),
        ("shrink", pick("shrink", 0.0, 20.0, jv::unum(0))),
        ("wall", pick("wall", 0.1, 10.0, jv::num(0.8))),
    ])
}

fn body_id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    (1..=40).contains(&b.len()) && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'.' | b':' | b'-'))
}

/// `cleanChoice(raw)`: what a part file keeps — printer, nozzle, material, bodies `{ id: material }`.
pub fn clean_choice(raw: Option<&Value>) -> Value {
    let Some(raw) = raw.filter(|r| r.is_object() && !r.is_array()) else { return Value::Null };
    let mut out = jv::Obj::new();
    let p = clean_printer(raw.get("printer"));
    if !p.is_null() {
        let mut rest = p.clone();
        jv::del(&mut rest, "nozzle");
        out.insert("printer".into(), rest);
        if num(raw.get("nozzle"), 0.1, 2.0).is_some() {
            out.insert("nozzle".into(), raw.get("nozzle").cloned().unwrap_or(Value::Null));
        } else if let Some(d) = p.get("nozzle") {
            out.insert("nozzle".into(), d.clone());
        }
    }
    let m = clean_material(raw.get("material"));
    if !m.is_null() {
        out.insert("material".into(), m);
    }
    if let Some(bodies) = raw.get("bodies").filter(|b| jv::truthy(Some(b)) && b.is_object()) {
        let mut b = jv::Obj::new();
        if let Some(map) = bodies.as_object() {
            for (id, v) in map.iter().take(2000) {
                if id_ok_body(id) {
                    let c = clean_material(Some(v));
                    if !c.is_null() {
                        b.insert(id.clone(), c);
                    }
                }
            }
        }
        if !b.is_empty() {
            out.insert("bodies".into(), Value::Object(b));
        }
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

fn id_ok_body(id: &str) -> bool {
    body_id_ok(id)
}

/// `choiceNozzle(kept)`: the nozzle the part is meant for — its own choice, else the printer's default.
pub fn choice_nozzle(kept: Option<&Value>) -> Value {
    fn nn(v: Option<&Value>) -> Option<&Value> {
        v.filter(|x| !x.is_null())
    }
    let n =
        nn(kept.and_then(|k| k.get("nozzle"))).or_else(|| nn(kept.and_then(|k| k.get("printer")).and_then(|p| p.get("nozzle")))).or_else(
            || nn(kept.and_then(|k| k.get("printer")).and_then(|p| p.get("nozzles")).and_then(Value::as_array).and_then(|a| a.first())),
        );
    n.cloned().unwrap_or(Value::Null)
}

pub const LISTS_KEY: &str = "partcraft.printlists";
pub const MY_PRINTER: &str = "My printer";

fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(x) => js::str_of(Some(x)),
    }
}

fn name_lower(v: &Value) -> String {
    js::lower(v.get("name").and_then(Value::as_str).unwrap_or(""))
}

fn same_names(a: &Value, b: &Value) -> bool {
    name_lower(a) == name_lower(b)
}

fn clean_list(list: Option<&Value>, f: fn(Option<&Value>) -> Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(arr) = list.and_then(Value::as_array) else { return out };
    for x in arr.iter().take(1000) {
        let c = f(Some(x));
        if c.is_null() {
            continue;
        }
        if !out.iter().any(|o| same_names(o, &c)) {
            out.push(c);
        }
        if out.len() >= MAX {
            break;
        }
    }
    out
}

fn clean_identity(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(Value::Null)
}

/// `cleanLists(l)`: the lists cleaned (entries once by name, at most `MAX` each).
pub fn clean_lists(l: Option<&Value>) -> Value {
    let printers = clean_list(l.and_then(|x| x.get("printers")), clean_printer);
    let materials = clean_list(l.and_then(|x| x.get("materials")), clean_material);
    jv::obj(vec![("printers", Value::Array(printers)), ("materials", Value::Array(materials))])
}

/// `listsFileText(l)`: the `.printers.json` file text.
pub fn lists_file_text(l: Option<&Value>) -> String {
    let c = clean_lists(l);
    let o = jv::obj(vec![
        ("format", "partcraft-printers".into()),
        ("version", jv::unum(1)),
        ("printers", c.get("printers").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("materials", c.get("materials").cloned().unwrap_or(Value::Array(Vec::new()))),
    ]);
    format!("{}\n", jv::stringify_pretty(&o, 1))
}

fn merge_lists(a: Option<&Value>, b: &[Value]) -> Vec<Value> {
    let mut combined: Vec<Value> = b.to_vec();
    for x in jv::arr(a) {
        if !b.iter().any(|y| same_names(x, y)) {
            combined.push(x.clone());
        }
    }
    clean_list(Some(&Value::Array(combined)), clean_identity)
}

/// `readListsFile(text, lists)`: `{ lists, n }` merged onto `lists`, or `Err("bad")` / `Err("empty")`.
pub fn read_lists_file(text: Option<&Value>, lists: Option<&Value>) -> Result<Value, String> {
    let mut parsed: Option<Value> = None;
    if let Some(s) = text.and_then(Value::as_str)
        && js::len16(s) <= 400_000
    {
        parsed = jv::parse(s);
    }
    let Some(j) = parsed else { return Err("bad".into()) };
    if !j.is_object() || j.get("format").and_then(Value::as_str) != Some("partcraft-printers") {
        return Err("bad".into());
    }
    let got = clean_lists(Some(&j));
    let gp = jv::arr(got.get("printers")).to_vec();
    let gm = jv::arr(got.get("materials")).to_vec();
    if gp.is_empty() && gm.is_empty() {
        return Err("empty".into());
    }
    let printers = merge_lists(lists.and_then(|l| l.get("printers")), &gp);
    let materials = merge_lists(lists.and_then(|l| l.get("materials")), &gm);
    let n = gp.len() + gm.len();
    Ok(jv::obj(vec![
        ("lists", jv::obj(vec![("printers", Value::Array(printers)), ("materials", Value::Array(materials))])),
        ("n", jv::unum(n)),
    ]))
}

/// `loadLists(storage)`: the saved lists, or the empty ones when storage is missing or not readable.
pub fn load_lists(get: Option<&dyn Fn(&str) -> Option<String>>) -> Value {
    let Some(f) = get else { return clean_lists(None) };
    let raw = f(LISTS_KEY);
    let s = match raw {
        Some(t) if !t.is_empty() => t,
        _ => "{}".into(),
    };
    match jv::parse(&s) {
        Some(v) => clean_lists(Some(&v)),
        None => clean_lists(None),
    }
}

/// `saveLists(l, storage)`: store the cleaned lists; false when storage is missing or the write is refused.
pub fn save_lists(lists: Option<&Value>, set: Option<&dyn Fn(&str, &str) -> bool>) -> bool {
    let Some(f) = set else { return false };
    let text = jv::stringify(&clean_lists(lists));
    f(LISTS_KEY, &text)
}

/// `keepChoice(lists, { printer, nozzle, material })`: what a part keeps — values copied.
pub fn keep_choice(lists: Option<&Value>, printer: Option<&Value>, nozzle: Option<&Value>, material: Option<&Value>) -> Value {
    let key = |v: Option<&Value>| -> String {
        match v {
            None | Some(Value::Null) => String::new(),
            Some(x) => js::str_of(Some(x)),
        }
    };
    let pname = js::lower(&key(printer));
    let mname = js::lower(&key(material));
    let p = jv::arr(lists.and_then(|l| l.get("printers"))).iter().find(|x| name_lower(x) == pname).cloned();
    let m = jv::arr(lists.and_then(|l| l.get("materials"))).iter().find(|x| name_lower(x) == mname).cloned();
    let mut out = jv::Obj::new();
    if let Some(p) = p {
        let mut pout = jv::Obj::new();
        if let Some(map) = p.as_object() {
            for (k, v) in map {
                if k != "nozzles" && k != "nozzle" {
                    pout.insert(k.clone(), v.clone());
                }
            }
        }
        let nozzles = jv::arr(p.get("nozzles")).to_vec();
        pout.insert("nozzles".into(), Value::Array(nozzles.clone()));
        out.insert("printer".into(), Value::Object(pout));
        let n = nozzle.filter(|v| !v.is_null());
        let hit = n.and_then(Value::as_f64).is_some_and(|nx| nozzles.iter().any(|y| y.as_f64() == Some(nx)));
        if hit {
            out.insert("nozzle".into(), n.cloned().unwrap_or(Value::Null));
        } else if let Some(d) = p.get("nozzle") {
            out.insert("nozzle".into(), d.clone());
        }
    }
    if let Some(m) = m {
        out.insert("material".into(), m);
    }
    Value::Object(out)
}

fn js_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn without_nozzle(v: &Value) -> Value {
    let mut o = jv::Obj::new();
    if let Some(map) = v.as_object() {
        for (k, val) in map {
            if k != "nozzle" {
                o.insert(k.clone(), val.clone());
            }
        }
    }
    Value::Object(o)
}

fn stable_json(v: &Value) -> String {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| js_cmp(a, b));
            let parts: Vec<String> =
                keys.iter().map(|k| format!("{}:{}", jv::stringify(&Value::String((*k).clone())), stable_json(&map[*k]))).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(stable_json).collect::<Vec<_>>().join(",")),
        other => jv::stringify(other),
    }
}

fn choice_eq(a: &Value, b: &Value) -> bool {
    stable_json(&without_nozzle(a)) == stable_json(&without_nozzle(b))
}

/// `choiceState(lists, kept)`: `{ printer, material }` — none / missing / same / differs (the nozzle does not count).
pub fn choice_state(lists: Option<&Value>, kept: Option<&Value>) -> Value {
    let st = |stored: Option<&Value>, list_key: &str| -> &'static str {
        let Some(stored) = stored.filter(|v| jv::truthy(Some(v))) else { return "none" };
        let sname = name_lower(stored);
        let list = jv::arr(lists.and_then(|l| l.get(list_key)));
        let Some(now) = list.iter().find(|x| name_lower(x) == sname) else { return "missing" };
        if choice_eq(now, stored) { "same" } else { "differs" }
    };
    let printer = st(kept.and_then(|k| k.get("printer")), "printers");
    let material = st(kept.and_then(|k| k.get("material")), "materials");
    jv::obj(vec![("printer", printer.into()), ("material", material.into())])
}

/// `updateChoice(lists, kept)`: copy the list's values over the kept ones (the nozzle choice stays).
pub fn update_choice(lists: Option<&Value>, kept: Option<&Value>) -> Value {
    let pv = kept.and_then(|k| k.get("printer")).and_then(|p| p.get("name")).cloned();
    let nv = kept.and_then(|k| k.get("nozzle")).cloned();
    let mv = kept.and_then(|k| k.get("material")).and_then(|m| m.get("name")).cloned();
    keep_choice(lists, pv.as_ref(), nv.as_ref(), mv.as_ref())
}

/// `effectiveBed(kept)`: the bed of the kept printer, or null.
pub fn effective_bed(kept: Option<&Value>) -> Value {
    match kept.and_then(|k| k.get("printer")).filter(|p| jv::truthy(Some(p))) {
        Some(p) => Value::Array(jv::arr(p.get("bed")).to_vec()),
        None => Value::Null,
    }
}

/// `bodyMaterial(kept, body)`: the body's own material, else the part's.
pub fn body_material(kept: Option<&Value>, body: Option<&Value>) -> Value {
    let m = clean_material(body.and_then(|b| b.get("material")));
    if !m.is_null() {
        return m;
    }
    match kept.and_then(|k| k.get("material")).filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

/// `bodyOwnMaterial(kept, id)`: a body's own material from the kept choice, or null.
pub fn body_own_material(kept: Option<&Value>, id: Option<&Value>) -> Value {
    let key = js::str_of(id);
    match kept.and_then(|k| k.get("bodies")).and_then(|b| b.get(&key)).filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

/// `groupByMaterial(items, kept)`: one group per material name, in the order first met.
pub fn group_by_material(items: Option<&Value>, kept: Option<&Value>) -> Vec<Value> {
    struct G {
        key: String,
        material: Value,
        items: Vec<Value>,
    }
    let mut groups: Vec<G> = Vec::new();
    for it in jv::arr(items) {
        let m = body_material(kept, Some(it));
        let k = if jv::truthy(Some(&m)) { js::lower(&js::str_of(m.get("name"))) } else { String::new() };
        let idx = match groups.iter().position(|g| g.key == k) {
            Some(i) => i,
            None => {
                groups.push(G { key: k, material: m, items: Vec::new() });
                groups.len() - 1
            }
        };
        groups[idx].items.push(it.clone());
    }
    groups.into_iter().map(|g| jv::obj(vec![("material", g.material), ("items", Value::Array(g.items))])).collect()
}

fn r6(v: f64) -> f64 {
    js::round(v * 1e6) / 1e6
}

/// `massAndCost(volumeMm3, material)`: mass in grams and cost from the price per kg, or null.
pub fn mass_and_cost(volume_mm3: f64, material: Option<&Value>) -> Value {
    let Some(m) = material.filter(|m| jv::truthy(Some(m))) else { return Value::Null };
    if !volume_mm3.is_finite() || volume_mm3 < 0.0 {
        return Value::Null;
    }
    let density = m.get("density").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let price = m.get("price").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let grams = volume_mm3 * density * 1e-6;
    let cost = grams / 1000.0 * price;
    jv::obj(vec![("grams", jv::num(r6(grams))), ("cost", jv::num(r6(cost)))])
}

/// `fitsBed(size, printer)`: does a part of size [x, y, z] mm go on the bed.
pub fn fits_bed(size: Option<&Value>, printer: Option<&Value>) -> bool {
    let Some(p) = printer.filter(|p| jv::truthy(Some(p))) else { return true };
    let Some(sa) = size.and_then(Value::as_array).filter(|a| a.len() == 3) else { return true };
    let (x, y, z) = (sa[0].as_f64().unwrap_or(f64::NAN), sa[1].as_f64().unwrap_or(f64::NAN), sa[2].as_f64().unwrap_or(f64::NAN));
    let bed = jv::arr(p.get("bed"));
    let (bx, by, bz) = (
        bed.first().and_then(Value::as_f64).unwrap_or(f64::NAN),
        bed.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN),
        bed.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN),
    );
    let e = 1e-6;
    if z > bz + e {
        return false;
    }
    if p.get("shape").and_then(Value::as_str) == Some("round") {
        return js::hypot2(x, y) <= bx + e;
    }
    (x <= bx + e && y <= by + e) || (y <= bx + e && x <= by + e)
}

/// `weights(bodies, kept, total)`: one row per material — `{ material, volume, grams, cost }`.
pub fn weights(bodies: Option<&Value>, kept: Option<&Value>, total: Option<f64>) -> Vec<Value> {
    let mut rows: Vec<(String, Value, f64)> = Vec::new();
    let mut add = |m: Value, v: f64| {
        let k = if jv::truthy(Some(&m)) { js::lower(&js::str_of(m.get("name"))) } else { String::new() };
        if let Some(r) = rows.iter_mut().find(|r| r.0 == k) {
            r.2 += v;
        } else {
            rows.push((k, m, v));
        }
    };
    let bar = bodies.and_then(Value::as_array);
    let bodies_ok =
        bar.is_some_and(|a| !a.is_empty() && a.iter().all(|b| b.get("volume").and_then(Value::as_f64).is_some_and(f64::is_finite)));
    if let Some(a) = bar.filter(|_| bodies_ok) {
        for b in a {
            let own = body_own_material(kept, b.get("id"));
            let m = if jv::truthy(Some(&own)) {
                own
            } else {
                match kept.and_then(|k| k.get("material")).filter(|v| jv::truthy(Some(v))) {
                    Some(v) => v.clone(),
                    None => Value::Null,
                }
            };
            let v = b.get("volume").and_then(Value::as_f64).unwrap_or(0.0).abs();
            add(m, v);
        }
    } else if let Some(t) = total.filter(|t| t.is_finite()) {
        let m = match kept.and_then(|k| k.get("material")).filter(|v| jv::truthy(Some(v))) {
            Some(v) => v.clone(),
            None => Value::Null,
        };
        add(m, t.abs());
    }
    rows.into_iter()
        .map(|(_, m, vol)| {
            let mut o = jv::obj(vec![("material", m.clone()), ("volume", jv::num(vol))]);
            let mc = mass_and_cost(vol, Some(&m));
            if !mc.is_null() {
                jv::set(&mut o, "grams", mc.get("grams").cloned().unwrap_or(Value::Null));
                jv::set(&mut o, "cost", mc.get("cost").cloned().unwrap_or(Value::Null));
            } else {
                jv::set(&mut o, "grams", Value::Null);
                jv::set(&mut o, "cost", Value::Null);
            }
            o
        })
        .collect()
}

/// `migrateBed(bed)`: the one bed settings kept before → a printer list (or empty).
pub fn migrate_bed(bed: Option<&Value>) -> Value {
    let Some(bed) = bed.filter(|b| jv::truthy(Some(b))) else { return Value::Array(Vec::new()) };
    let p = clean_printer(Some(&json_like(&[
        ("name", MY_PRINTER.into()),
        ("bed", bed.clone()),
        ("nozzles", Value::Array(vec![jv::num(0.4)])),
    ])));
    if p.is_null() { Value::Array(Vec::new()) } else { Value::Array(vec![p]) }
}

fn json_like(kv: &[(&str, Value)]) -> Value {
    let mut o = jv::Obj::new();
    for (k, v) in kv {
        o.insert((*k).into(), v.clone());
    }
    Value::Object(o)
}

fn put(list: &[Value], e: Option<&Value>, kind: &str, replace: bool) -> Value {
    let f: fn(Option<&Value>) -> Value = if kind == "printers" { clean_printer } else { clean_material };
    let c = f(e);
    if c.is_null() {
        return Value::Null;
    }
    let has = list.iter().any(|x| same_names(x, &c));
    if has && !replace {
        return Value::Null;
    }
    if has {
        Value::Array(list.iter().map(|x| if same_names(x, &c) { c.clone() } else { x.clone() }).collect())
    } else {
        let mut out = list.to_vec();
        out.push(c);
        out.truncate(MAX);
        Value::Array(out)
    }
}

/// `addEntry(list, e, kind)`: append an entry (null when it is not right or the name is taken).
pub fn add_entry(list: Option<&Value>, e: Option<&Value>, kind: &str) -> Value {
    put(jv::arr(list), e, kind, false)
}

/// `changeEntry(list, e, kind)`: replace the entry of the same name (or append it).
pub fn change_entry(list: Option<&Value>, e: Option<&Value>, kind: &str) -> Value {
    put(jv::arr(list), e, kind, true)
}

/// `removeEntry(list, name)`: the list without entries of that name (case-insensitive).
pub fn remove_entry(list: Option<&Value>, name: Option<&Value>) -> Value {
    let target = js::lower(&js_string(name));
    let out: Vec<Value> = jv::arr(list).iter().filter(|x| name_lower(x) != target).cloned().collect();
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::read_part;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }

    #[test]
    fn part_print_choice_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_print_choice_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![("MAX", jv::unum(MAX)), ("KINDS", Value::Array(KINDS.iter().map(|k| (*k).into()).collect()))]),
            "0d21feea68c6a3ce",
        );
        let pr = |extra: Value| -> Value {
            merge(
                json!({"name": "P1", "bed": [220, 220, 250], "nozzles": [0.4, 0.6, 0.4, 0.8], "nozzle": 0.6, "kind": "filament", "shape": "rect", "origin": "frontleft"}),
                extra,
            )
        };
        let printers = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            pr(json!({})),
            pr(json!({"kind": "resin", "shape": "round", "origin": "centre"})),
            pr(json!({"kind": "bad", "shape": "x", "origin": "y"})),
            pr(json!({"name": "  a\u{1}b\u{7f} "})),
            pr(json!({"name": ""})),
            pr(json!({"name": null})),
            pr(json!({"name": 5})),
            pr(json!({"name": "n".repeat(80)})),
            pr(json!({"bed": [220, 220]})),
            pr(json!({"bed": [220, 220, "250"]})),
            pr(json!({"bed": [9.9, 220, 250]})),
            pr(json!({"bed": [220, 2000, 5000]})),
            pr(json!({"bed": [220, 220, 5000.1]})),
            pr(json!({"bed": null})),
            pr(json!({"bed": "220"})),
            pr(json!({"bed": [10, 10, 10]})),
            pr(json!({"nozzles": "x"})),
            pr(json!({"nozzles": null})),
            pr(json!({"nozzles": []})),
            pr(json!({"nozzles": [], "nozzle": 0.4})),
            pr(json!({"nozzles": [0.4, "0.6", 2, 2.1, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 0.9, 1.1], "nozzle": 0.5})),
            pr(json!({"nozzles": [0.4, 0.6], "nozzle": 0.8})),
            pr(json!({"nozzles": [0.4, 0.6], "nozzle": "0.6"})),
            pr(json!({"nozzles": [0.4, 0.4, 0.4]})),
            pr(json!({"nozzles": [0.4, 0.6, 0.4]})),
        ];
        check("printers", &Value::Array(printers.iter().map(|p| clean_printer(Some(p))).collect()), "bb108c429a19f2fa");
        let materials = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            pr(json!({})),
            json!({"name": "PLA", "kind": "PLA", "density": 1240, "price": 25, "shrink": 0.5, "wall": 0.4}),
            json!({"name": "PetG", "kind": "PETG", "density": 1270}),
            json!({"name": "X", "kind": "unknown", "density": 1500, "price": 0, "shrink": 0, "wall": 0.8}),
            json!({"name": "Min", "kind": "other", "density": 100, "price": 0, "shrink": 0, "wall": 0.1}),
            json!({"name": "Max", "kind": "resin", "density": 30000, "price": 100000, "shrink": 20, "wall": 10}),
            json!({"name": "BadD", "density": 99.9}),
            json!({"name": "BadD2", "density": 30000.1}),
            json!({"name": "D1", "density": "1240"}),
            json!({"name": "M", "density": 1200, "price": -1, "shrink": -1, "wall": 0.05}),
            json!({"name": "M2", "density": 1200, "price": 100001, "shrink": 21, "wall": 11}),
            json!({"name": "  a\u{1}b\u{7f} ", "density": 1200}),
            json!({"name": "  ", "density": 1200}),
            json!({"name": null, "density": 1200}),
            json!({"name": "n".repeat(80), "density": 1200}),
        ];
        check("materials", &Value::Array(materials.iter().map(|m| clean_material(Some(m))).collect()), "e985bc55c30d6296");
        let printer = pr(json!({}));
        let material = json!({"name": "PLA", "kind": "PLA", "density": 1240});
        let choices = vec![
            json!(null),
            json!([]),
            json!("x"),
            json!({}),
            json!({"printer": printer}),
            json!({"printer": printer, "nozzle": 0.5}),
            json!({"printer": printer, "nozzle": 0.05}),
            json!({"printer": pr(json!({"nozzles": [], "nozzle": 0.4})), "nozzle": 0.05}),
            json!({"material": material}),
            json!({"printer": printer, "material": material}),
            json!({"printer": printer, "material": material, "nozzle": 0.4}),
            json!({"bodies": {"b1": material, "bad id!": material, "a.b:c-d_e": material, "x": null, "y": {"name": "PETG", "density": 1270}, "z": {"name": "Bad", "density": 5}}}),
            json!({"bodies": [material]}),
            json!({"bodies": null}),
            json!({"printer": null, "material": null}),
            json!({"nozzle": 0.5}),
            json!({"printer": printer, "bodies": {"f1": material, "f2": {"name": "PETG", "density": 1270, "kind": "PETG"}}}),
        ];
        check("choices", &Value::Array(choices.iter().map(|c| clean_choice(Some(c))).collect()), "1506e82fb3876cd3");
        let cn_cases = vec![
            json!(null),
            json!({}),
            json!({"nozzle": 0.5}),
            json!({"printer": {"nozzle": 0.4}}),
            json!({"printer": {"nozzles": [0.6, 0.8]}}),
            json!({"nozzle": 0, "printer": {"nozzle": 0.4}}),
            json!({"nozzle": null, "printer": {"nozzle": 0.4, "nozzles": [0.6]}}),
            json!({"printer": {"nozzles": []}}),
        ];
        check("choiceNozzle", &Value::Array(cn_cases.iter().map(|k| choice_nozzle(Some(k))).collect()), "a25050b0fcd47489");
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let pc_cases = vec![
            json!(null),
            json!({}),
            json!("x"),
            json!([]),
            json!({"printer": printer}),
            json!({"printer": printer, "material": material, "nozzle": 0.5}),
            json!({"material": {"name": "PLA", "density": 1240}, "bodies": {"b1": material}}),
        ];
        check("partChoice", &Value::Array(pc_cases.into_iter().map(|v| r(json!({"printChoice": v}))).collect()), "dd1c982121c57618");
        let all = r(json!({
            "features": [
                {"id": "f1", "type": "sketch", "name": "S", "plane": {"kind": "base", "name": "top"}, "sketch": {"entities": [], "constraints": []}},
                {"id": "f2", "type": "thread", "name": "T", "form": "iso", "size": "M6", "faces": [], "clearance": 0.15, "followClearance": true}
            ],
            "nozzle": 0.4, "printChoice": {"printer": printer, "material": material, "nozzle": 0.4}, "printClearance": 0.3
        }));
        check("partAll", &all, "b3a881fb56de8390");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn print_lists_rest_match_the_js_under_node() {
        // the hashes of `node tests/asm_print_lists_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![
                ("MAX", jv::unum(MAX)),
                ("KINDS", Value::Array(KINDS.iter().map(|k| (*k).into()).collect())),
                ("LISTS_KEY", LISTS_KEY.into()),
                ("MY_PRINTER", MY_PRINTER.into()),
            ]),
            "93e4a7af699b6d3b",
        );
        let pr = |name: &str, extra: Value| -> Value {
            merge(json!({"name": name, "bed": [220, 220, 250], "nozzles": [0.4, 0.6], "nozzle": 0.4}), extra)
        };
        let mat = |name: &str, extra: Value| -> Value {
            merge(json!({"name": name, "kind": "PLA", "density": 1240, "price": 25, "shrink": 0.5, "wall": 0.4}), extra)
        };
        let cl_cases = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            json!({"printers": [pr("A", json!({})), pr("a", json!({})), pr("B", json!({})), {"name": "bad"}, null, 5],
                "materials": [mat("PLA", json!({})), mat("pla", json!({})), mat("PetG", json!({"kind": "PETG", "density": 1270})), {"name": "Bad", "density": 5}]}),
            json!({"printers": "x", "materials": null}),
            json!({"printers": (0..205).map(|i| pr(&format!("P{i}"), json!({}))).collect::<Vec<_>>()}),
            json!({"printers": (0..205).map(|i| pr(&format!("P{}", (i % 150) + 1), json!({}))).collect::<Vec<_>>()}),
            json!({"materials": (0..205).map(|i| mat(&format!("M{i}"), json!({}))).collect::<Vec<_>>()}),
            json!({"printers": (0..1005).map(|i| pr(&format!("P{i}"), json!({}))).collect::<Vec<_>>()}),
        ];
        check("cleanLists", &Value::Array(cl_cases.iter().map(|l| clean_lists(Some(l))).collect()), "c9eeebb9fba42c98");
        let small = json!({"printers": [pr("My P", json!({"nozzles": [0.4, 0.6, 0.4], "nozzle": 0.6, "kind": "resin", "shape": "round", "origin": "centre"}))],
            "materials": [mat("PLA", json!({"price": 25.5}))]});
        let text = lists_file_text(Some(&small));
        check(
            "fileText",
            &Value::Array(vec![
                Value::String(text.clone()),
                Value::String(lists_file_text(Some(&json!({})))),
                Value::String(lists_file_text(Some(&Value::Null))),
            ]),
            "5b40ec2cbef1dc77",
        );
        let rf = |t: Value, lists: Option<&Value>| -> Value {
            match read_lists_file(Some(&t), lists) {
                Ok(v) => v,
                Err(e) => json!({"error": e}),
            }
        };
        let big = format!(
            "{{\"format\":\"partcraft-printers\",\"printers\":[{}]{{\"name\":\"Z\",\"bed\":[220,220,250]}}],\"materials\":[]}}",
            ""
        );
        let big = format!(
            "{{\"format\":\"partcraft-printers\",\"printers\":[{}{{\"name\":\"Z\",\"bed\":[220,220,250]}}],\"materials\":[]}}",
            "{\"name\":\"A\",\"bed\":[220,220,250]},".repeat(600)
        );
        let _ = big;
        let lists9 = json!({"printers": [pr("Other", json!({})), pr("my p", json!({"nozzles": [0.8]}))],
            "materials": [mat("PLA", json!({"density": 1200})), mat("ABS", json!({"kind": "ABS", "density": 1050}))]});
        check(
            "readFile",
            &Value::Array(vec![
                rf(json!(text), None),
                rf(json!("bad"), None),
                rf(Value::Null, None),
                rf(json!(5), None),
                rf(json!("{\"format\":\"other\"}"), None),
                rf(json!("{\"format\":\"partcraft-printers\",\"printers\":[],\"materials\":[]}"), None),
                rf(
                    json!("{\"format\":\"partcraft-printers\",\"printers\":[{\"name\":\"A\",\"bed\":[220,220,250]}],\"materials\":[]}"),
                    None,
                ),
                rf(
                    json!(
                        "{\"format\":\"partcraft-printers\",\"printers\":[{\"name\":\"A\",\"bed\":[220,220,250]},{\"name\":\"a\",\"bed\":[200,200,200]}],\"materials\":[{\"name\":\"PLA\",\"density\":1240}]}"
                    ),
                    None,
                ),
                rf(json!(text), Some(&lists9)),
                rf(json!("x".repeat(400001)), None),
                rf(json!(big), None),
            ]),
            "f6ca50d158c6ee7b",
        );
        let lists = json!({"printers": [pr("P1", json!({"nozzles": [0.4, 0.6, 0.8], "nozzle": 0.6})), pr("P2", json!({"nozzles": [], "nozzle": 0.4}))],
            "materials": [mat("PLA", json!({})), mat("PETG", json!({"kind": "PETG", "density": 1270}))]});
        let kc = |p: Option<&str>, n: Option<f64>, m: Option<&str>| -> Value {
            let pv = p.map(|s| Value::String(s.into()));
            let nv = n.map(jv::num);
            let mv = m.map(|s| Value::String(s.into()));
            keep_choice(Some(&lists), pv.as_ref(), nv.as_ref(), mv.as_ref())
        };
        check(
            "keep",
            &Value::Array(vec![
                kc(Some("p1"), Some(0.4), Some("pla")),
                kc(Some("P1"), Some(1.2), None),
                kc(Some("P2"), Some(0.4), None),
                kc(Some("P1"), Some(0.6), Some("PetG")),
                kc(Some("nope"), None, Some("nope")),
                kc(None, None, None),
                kc(None, Some(0.4), None),
                keep_choice(Some(&json!({"printers": [], "materials": []})), Some(&json!("P1")), Some(&json!(0.4)), Some(&json!("PLA"))),
            ]),
            "89155ae9374ab0b1",
        );
        let kept = keep_choice(Some(&lists), Some(&json!("P1")), Some(&json!(0.4)), Some(&json!("PLA")));
        let p0 = jv::arr(lists.get("printers")).first().cloned().unwrap_or(Value::Null);
        let m0 = jv::arr(lists.get("materials")).first().cloned().unwrap_or(Value::Null);
        let mut p0n = p0.clone();
        jv::set(&mut p0n, "nozzle", jv::num(0.8));
        let mut p0bed = p0.clone();
        jv::set(&mut p0bed, "bed", json!([200, 200, 200]));
        check(
            "choiceState",
            &Value::Array(vec![
                choice_state(Some(&lists), Some(&kept)),
                choice_state(Some(&lists), Some(&Value::Null)),
                choice_state(Some(&lists), Some(&json!({}))),
                choice_state(Some(&lists), Some(&json!({"printer": p0n, "material": m0}))),
                choice_state(Some(&lists), Some(&json!({"printer": p0bed, "material": {"name": "PLA", "density": 1200}}))),
                choice_state(
                    Some(&lists),
                    Some(&json!({"printer": {"name": "Gone", "bed": [220, 220, 250]}, "material": {"name": "Gone", "density": 1}})),
                ),
                choice_state(
                    Some(&lists),
                    Some(&json!({"material": {"name": "PLA", "density": 1240, "price": 25, "shrink": 0.5, "wall": 0.4}})),
                ),
            ]),
            "7abf6f7cf7e5fc5d",
        );
        check(
            "updateChoice",
            &Value::Array(vec![
                update_choice(Some(&lists), Some(&kept)),
                update_choice(Some(&lists), Some(&json!({}))),
                update_choice(Some(&lists), Some(&Value::Null)),
            ]),
            "c994b5e0b319207b",
        );
        check(
            "beds",
            &Value::Array(vec![effective_bed(None), effective_bed(Some(&json!({}))), effective_bed(Some(&kept))]),
            "d637eb5c2141ac82",
        );
        let k2 = json!({"material": clean_material(Some(&mat("PLA", json!({})))), "bodies": {"b1": clean_material(Some(&mat("PETG", json!({"kind": "PETG", "density": 1270})))), "b2": null}});
        check(
            "bodies",
            &Value::Array(vec![
                body_material(Some(&k2), Some(&json!({"material": mat("PETG", json!({"density": 1270}))}))),
                body_material(Some(&k2), Some(&json!({"material": {"name": "bad", "density": 1}}))),
                body_material(Some(&k2), Some(&json!({}))),
                body_material(None, Some(&json!({}))),
                body_own_material(Some(&k2), Some(&json!("b1"))),
                body_own_material(Some(&k2), Some(&json!("b2"))),
                body_own_material(Some(&k2), Some(&json!("b9"))),
                body_own_material(None, Some(&json!("b1"))),
            ]),
            "80e6a821a16891b0",
        );
        check(
            "groups",
            &Value::Array(vec![
                Value::Array(group_by_material(
                    Some(&json!([
                        {"id": "a", "material": mat("PETG", json!({"kind": "PETG", "density": 1270}))}, {"id": "b"},
                        {"id": "c", "material": mat("PETG", json!({"density": 1270}))}, {"id": "d", "material": {"name": "bad", "density": 1}},
                        {"id": "e", "material": mat("PLA", json!({}))}
                    ])),
                    Some(&k2),
                )),
                Value::Array(group_by_material(Some(&json!([{"id": "a"}, {"id": "b"}])), None)),
                Value::Array(group_by_material(Some(&json!([])), Some(&k2))),
            ]),
            "38f2a2aa1d42d829",
        );
        check(
            "mass",
            &Value::Array(vec![
                mass_and_cost(1000.0, Some(&json!({"density": 1240, "price": 25}))),
                mass_and_cost(0.0, Some(&json!({"density": 1240, "price": 25}))),
                mass_and_cost(-1.0, Some(&json!({"density": 1240, "price": 25}))),
                mass_and_cost(f64::NAN, Some(&json!({"density": 1240, "price": 25}))),
                mass_and_cost(1000.0, None),
                mass_and_cost(1000.0, Some(&json!({}))),
                mass_and_cost(12345.678, Some(&json!({"density": 1270, "price": 19.99}))),
                mass_and_cost(1e9, Some(&json!({"density": 1240, "price": 25}))),
            ]),
            "6ea56bf60775e319",
        );
        let pr0 = jv::arr(lists.get("printers")).first().cloned().unwrap_or(Value::Null);
        check(
            "fits",
            &Value::Array(vec![
                fits_bed(Some(&json!([200, 200, 200])), Some(&pr0)).into(),
                fits_bed(Some(&json!([200, 200, 250.0000005])), Some(&pr0)).into(),
                fits_bed(Some(&json!([200, 200, 250.01])), Some(&pr0)).into(),
                fits_bed(Some(&json!([250, 200, 100])), Some(&pr0)).into(),
                fits_bed(Some(&json!([300, 200, 100])), Some(&pr0)).into(),
                fits_bed(Some(&json!([200, 200])), Some(&pr0)).into(),
                fits_bed(None, Some(&pr0)).into(),
                fits_bed(Some(&json!([1000, 1000, 10])), None).into(),
                fits_bed(Some(&json!([100, 200, 100])), Some(&json!({"bed": [300, 300, 300], "shape": "round"}))).into(),
                fits_bed(Some(&json!([300, 300, 100])), Some(&json!({"bed": [300, 300, 300], "shape": "round"}))).into(),
                fits_bed(Some(&json!([300, 300, 100])), Some(&json!({"bed": [500, 500, 300], "shape": "rect"}))).into(),
            ]),
            "8d4f648bc260c621",
        );
        let w = |b: Value, k: Value, t: Option<f64>| -> Value { Value::Array(weights(Some(&b), Some(&k), t)) };
        let mat_pla = clean_material(Some(&mat("PLA", json!({}))));
        check(
            "weights",
            &Value::Array(vec![
                w(json!([{"id": "b1", "volume": 1000}, {"id": "b2", "volume": 2000}]), k2.clone(), None),
                w(json!([{"id": "b1", "volume": 1000}, {"id": "b2", "volume": 2000}]), json!({"material": mat_pla}), None),
                w(json!([{"id": "b1", "volume": 1000}, {"id": "x", "volume": 500}]), k2.clone(), None),
                w(json!([]), k2.clone(), Some(3000.0)),
                w(json!([{"id": "b1", "volume": 1000}]), k2.clone(), Some(3000.0)),
                w(json!([{"id": "b1", "volume": "x"}]), k2.clone(), Some(3000.0)),
                Value::Array(weights(None, None, Some(3000.0))),
                Value::Array(weights(None, None, None)),
                w(json!([{"id": "b1", "volume": 1000.5}, {"id": "b2", "volume": 2000.25}]), k2.clone(), None),
                w(json!([{"id": "b1", "volume": 1000}, {"id": "b3", "volume": 1000}]), k2.clone(), None),
            ]),
            "7d5b48c8417c1e3f",
        );
        check(
            "migrate",
            &Value::Array(vec![
                migrate_bed(None),
                migrate_bed(Some(&Value::Null)),
                migrate_bed(Some(&json!(false))),
                migrate_bed(Some(&json!([220, 220, 250]))),
                migrate_bed(Some(&json!([1, 2]))),
                migrate_bed(Some(&json!("220"))),
            ]),
            "c1999d355d8556b0",
        );
        let base = json!([pr("A", json!({})), pr("B", json!({})), pr("C", json!({}))]);
        check(
            "edits",
            &Value::Array(vec![
                add_entry(Some(&base), Some(&pr("D", json!({}))), "printers"),
                add_entry(Some(&base), Some(&pr("a", json!({}))), "printers"),
                add_entry(Some(&base), Some(&json!({"name": "bad"})), "printers"),
                change_entry(Some(&base), Some(&pr("b", json!({"bed": [300, 300, 300]}))), "printers"),
                change_entry(Some(&base), Some(&pr("Z", json!({}))), "printers"),
                remove_entry(Some(&base), Some(&json!("a"))),
                remove_entry(Some(&base), Some(&json!("B"))),
                remove_entry(Some(&base), Some(&json!("zzz"))),
                add_entry(Some(&json!([mat("PLA", json!({}))])), Some(&mat("PETG", json!({"kind": "PETG", "density": 1270}))), "materials"),
                add_entry(Some(&json!([mat("PLA", json!({}))])), Some(&mat("pla", json!({"density": 1200}))), "materials"),
                remove_entry(Some(&json!([mat("PLA", json!({})), mat("PETG", json!({}))])), Some(&json!("PETG"))),
                change_entry(Some(&json!([mat("PLA", json!({}))])), Some(&mat("PLA", json!({"density": 1200}))), "materials"),
            ]),
            "6cfe1663de68aab1",
        );
        let store = std::cell::RefCell::new(std::collections::HashMap::<String, String>::new());
        let fake_get = |k: &str| store.borrow().get(k).cloned();
        let fake_set = |k: &str, v: &str| {
            store.borrow_mut().insert(k.to_string(), v.to_string());
            true
        };
        let loads = Value::Array(vec![
            load_lists(None),
            load_lists(Some(&fake_get)),
            load_lists(Some(&|_| None)),
            load_lists(Some(&|_| Some("not json".into()))),
            load_lists(Some(&|_| Some(String::new()))),
        ]);
        let save1 = save_lists(Some(&small), Some(&fake_set));
        let stored = store.borrow().get(LISTS_KEY).cloned().map_or(Value::Null, |s| Value::String(s));
        let loaded = load_lists(Some(&fake_get));
        let save_bad = save_lists(Some(&small), Some(&|_, _| false));
        let save_none = save_lists(Some(&small), None);
        let save_throw = save_lists(Some(&small), Some(&|_, _| false));
        check(
            "storage",
            &jv::obj(vec![
                ("loads", loads),
                ("saved", Value::Array(vec![save1.into(), stored, loaded, save_bad.into(), save_none.into(), save_throw.into()])),
            ]),
            "091fee3d43cc517b",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
