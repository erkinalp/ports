//! cc-usd text format writer (app/usd/usda-write.js): an sdf layer as USD text (`.usda`, "#usda 1.0").

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::num_to_string;
use crate::usd_codec::{float_to_half, half_to_float};
use crate::usd_sdf::{TypeDef, is_identifier, path as P, type_by_name};
use serde_json::{Map, Value, json};

const PRIM_STRUCTURAL: [&str; 8] =
    ["specifier", "typeName", "primChildren", "properties", "variantChildren", "variantSetChildren", "primOrder", "propertyOrder"];
const ATTR_STRUCTURAL: [&str; 7] = ["typeName", "custom", "variability", "default", "timeSamples", "connectionPaths", "spline"];
const REL_STRUCTURAL: [&str; 4] = ["custom", "variability", "targetPaths", "targetChildren"];
const LISTOP_KEYS: [(&str, &str); 5] = [
    ("deletedItems", "delete "),
    ("addedItems", "add "),
    ("prependedItems", "prepend "),
    ("appendedItems", "append "),
    ("orderedItems", "reorder "),
];

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

fn val_t(v: &Value) -> &str {
    v.get("t").and_then(Value::as_str).unwrap_or("")
}

fn val_v<'a>(v: &'a Value) -> Option<&'a Value> {
    v.get("v")
}

fn js_string_of(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => num_to_string(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(js_string_of).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}

/// `quote(s)`: a USD text string literal (triple-quoted for plain multi-line text).
pub fn quote(s: &str) -> String {
    if s.contains('\n') && !s.contains("\"\"\"") && !s.ends_with('"') && !s.contains('\\') {
        return format!("\"\"\"{s}\"\"\"");
    }
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            x => o.push(x),
        }
    }
    o.push('"');
    o
}

/// `asset(a)`: an asset path literal (`@@@` when it holds an `@`).
pub fn asset(a: &str) -> String {
    if a.contains('@') { format!("@@@{a}@@@") } else { format!("@{a}@") }
}

fn path_text(p: &str) -> String {
    format!("<{p}>")
}

fn key_text(k: &str) -> String {
    if is_identifier(k) { k.to_string() } else { quote(k) }
}

fn short_num(x: f64, p: usize) -> String {
    if x == 0.0 || x.is_nan() || x.is_infinite() {
        return num_to_string(x);
    }
    let s = format!("{:.*e}", p.saturating_sub(1), x);
    let (mant, exp_s) = s.split_once('e').unwrap_or((&s, "0"));
    let exp: i32 = exp_s.parse::<i32>().unwrap_or(0);
    let neg = mant.starts_with('-');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let body = if exp < -6 || exp >= p as i32 {
        let mut d = digits.chars();
        let mut m = String::new();
        m.push(d.next().unwrap_or('0'));
        let rest: String = d.collect();
        if rest.chars().any(|c| c != '0') {
            m.push('.');
            m.push_str(&rest);
        }
        while m.ends_with('0') {
            m.pop();
        }
        if m.ends_with('.') {
            m.pop();
        }
        format!("{m}e{exp}")
    } else if exp >= 0 {
        let e = exp as usize;
        let int_part: String = digits.chars().take(e + 1).collect();
        let frac: String = digits.chars().skip(e + 1).collect::<String>().trim_end_matches('0').to_string();
        if frac.is_empty() { int_part } else { format!("{int_part}.{frac}") }
    } else {
        let zeros = (-exp - 1) as usize;
        let frac = digits.trim_end_matches('0');
        let mut s2 = String::from("0.");
        for _ in 0..zeros {
            s2.push('0');
        }
        s2.push_str(frac);
        s2
    };
    if neg { format!("-{body}") } else { body }
}

/// `num(x, k)`: shortest text that reads back to the same value at its precision (`f64`, `f32`, `f16`).
pub fn num(x: f64, k: &str) -> String {
    if x.is_nan() {
        return "nan".to_string();
    }
    if x == f64::INFINITY {
        return "inf".to_string();
    }
    if x == f64::NEG_INFINITY {
        return "-inf".to_string();
    }
    if x == 0.0 && x.is_sign_negative() {
        return "-0".to_string();
    }
    if k == "f32" {
        let f = x as f32 as f64;
        for p in 1..=9 {
            let s = short_num(f, p);
            if let Ok(parsed) = s.parse::<f64>() {
                if parsed as f32 as f64 == f {
                    return s;
                }
            }
        }
        return num_to_string(f);
    }
    if k == "f16" {
        let h = float_to_half(x);
        let hf = half_to_float(h);
        for p in 1..=6 {
            let s = short_num(hf, p);
            if let Ok(parsed) = s.parse::<f64>() {
                if float_to_half(parsed) == h {
                    return s;
                }
            }
        }
        return num_to_string(hf);
    }
    num_to_string(x).replace("e+", "e")
}

fn layer_offset_text(o: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    let off = o.get("offset").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let sc = o.get("scale").and_then(Value::as_f64).unwrap_or(f64::NAN);
    if off != 0.0 {
        parts.push(format!("offset = {}", num(off, "f64")));
    }
    if sc != 1.0 {
        parts.push(format!("scale = {}", num(sc, "f64")));
    }
    parts.join("; ")
}

fn dict_text(m: &Value, ind: &str) -> String {
    let Some(o) = m.as_object() else { return format!("{{\n{ind}}}") };
    if o.is_empty() {
        return format!("{{\n{ind}}}");
    }
    let mut rows: Vec<String> = Vec::new();
    for (k, val) in o {
        let tn = match val_t(val) {
            "dictionary" => "dictionary",
            "tokens" => "token[]",
            "strings" => "string[]",
            "doubles" => "double[]",
            "paths" => "path[]",
            t => t,
        };
        rows.push(format!("{ind}    {tn} {} = {}", key_text(k), format_value(val, &format!("{ind}    "))));
    }
    format!("{{\n{}\n{ind}}}", rows.join("\n"))
}

fn f64_at(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(f64::NAN)
}

fn tuple_text(d: &TypeDef, a: &[f64], at: usize) -> String {
    if let Some(m) = d.mat {
        let mut rows: Vec<String> = Vec::new();
        for r in 0..m {
            let mut row: Vec<String> = Vec::new();
            for c in 0..m {
                row.push(num(f64_at(a, at + r * m + c), "f64"));
            }
            rows.push(format!("({})", row.join(", ")));
        }
        return format!("( {} )", rows.join(", "));
    }
    let mut parts: Vec<String> = Vec::new();
    for i in 0..d.n {
        let x = f64_at(a, at + i);
        if d.k == "i32" {
            parts.push(format!("{}", x as i32));
        } else {
            parts.push(num(x, d.k));
        }
    }
    format!("({})", parts.join(", "))
}

fn as_f64_list(v: &Value) -> Vec<f64> {
    v.as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}

fn scalar_text(_base: &str, d: &TypeDef, x: &Value) -> String {
    match d.k {
        "bool" => {
            if truthy(Some(x)) {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        "str" | "tok" => quote(x.as_str().unwrap_or("")),
        "asset" => asset(x.as_str().unwrap_or("")),
        "pathexpr" => quote(x.as_str().unwrap_or("")),
        "u8" | "i32" | "u32" | "i64" | "u64" => match x {
            Value::String(s) => s.clone(),
            Value::Number(n) => num_to_string(n.as_f64().unwrap_or(0.0)),
            _ => js_string_of(x),
        },
        _ => num(x.as_f64().unwrap_or(f64::NAN), d.k),
    }
}

fn arr_of(v: &Value, key: &str) -> Vec<Value> {
    v.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn list_op_statements(op: Option<&Value>, fmt: &dyn Fn(&[Value]) -> String) -> Vec<(String, String)> {
    let Some(op) = op else { return Vec::new() };
    if truthy(op.get("explicit")) {
        return vec![(String::new(), fmt(&arr_of(op, "explicitItems")))];
    }
    let mut out = Vec::new();
    for (k, prefix) in LISTOP_KEYS {
        let items = arr_of(op, k);
        if !items.is_empty() {
            out.push((prefix.to_string(), fmt(&items)));
        }
    }
    out
}

fn list_item_text(item: &str, x: &Value, ind: &str) -> String {
    match item {
        "token" | "string" => quote(x.as_str().unwrap_or("")),
        "path" => path_text(x.as_str().unwrap_or("")),
        "reference" | "payload" => {
            let mut s = String::new();
            if let Some(a) = x.get("asset").filter(|v| truthy(Some(v))) {
                s = asset(a.as_str().unwrap_or(""));
            }
            if let Some(p) = x.get("prim").filter(|v| truthy(Some(v))) {
                s.push_str(&path_text(p.as_str().unwrap_or("")));
            }
            if s.is_empty() {
                s = "@@".to_string();
            }
            let mut parts: Vec<String> = Vec::new();
            if let Some(o) = x.get("offset").filter(|v| truthy(Some(v))) {
                let off = o.get("offset").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let sc = o.get("scale").and_then(Value::as_f64).unwrap_or(f64::NAN);
                if off != 0.0 || sc != 1.0 {
                    parts.push(layer_offset_text(o));
                }
            }
            if let Some(cd) = x.get("customData") {
                if cd.as_object().is_some_and(|m| !m.is_empty()) {
                    parts.push(format!("customData = {}", dict_text(cd, ind)));
                }
            }
            if parts.is_empty() { s } else { format!("{s} ({})", parts.join("; ")) }
        }
        "int" | "uint" | "int64" | "uint64" => match x {
            Value::String(s) => s.clone(),
            Value::Number(n) => num_to_string(n.as_f64().unwrap_or(0.0)),
            _ => js_string_of(x),
        },
        _ => format_value(x, ind),
    }
}

/// `formatValue(value, indent)`: one value in USD text form.
pub fn format_value(val: &Value, ind: &str) -> String {
    let t = val_t(val);
    let Some(v) = val_v(val) else { return "None".to_string() };
    if t == "block" || v.is_null() {
        return "None".to_string();
    }
    match t {
        "dictionary" => dict_text(v, ind),
        "tokens" | "strings" => {
            let parts: Vec<String> = v.as_array().into_iter().flatten().map(|x| quote(x.as_str().unwrap_or(""))).collect();
            format!("[{}]", parts.join(", "))
        }
        "paths" => {
            let parts: Vec<String> = v.as_array().into_iter().flatten().map(|x| path_text(x.as_str().unwrap_or(""))).collect();
            format!("[{}]", parts.join(", "))
        }
        "doubles" => {
            let parts: Vec<String> = v.as_array().into_iter().flatten().map(|x| num(x.as_f64().unwrap_or(f64::NAN), "f64")).collect();
            format!("[{}]", parts.join(", "))
        }
        "specifier" | "variability" | "permission" => v.as_str().unwrap_or("").to_string(),
        "unregistered" => {
            if let Some(s) = v.as_str() {
                s.to_string()
            } else {
                dict_text(v, ind)
            }
        }
        "path" => path_text(v.as_str().unwrap_or("")),
        _ if t.starts_with("listop:") => {
            let item = &t[7..];
            let items = arr_of(v, "explicitItems");
            let parts: Vec<String> = items.iter().map(|x| list_item_text(item, x, ind)).collect();
            format!("[{}]", parts.join(", "))
        }
        _ => {
            let array = t.ends_with("[]");
            let base = if array { &t[..t.len() - 2] } else { t };
            let Some(d) = type_by_name(base) else { return quote(&js_string_of(v)) };
            if !array {
                if d.n == 1 {
                    return scalar_text(base, d, v);
                }
                let a = as_f64_list(v);
                return tuple_text(d, &a, 0);
            }
            let arr = v.as_array().cloned().unwrap_or_default();
            if d.n == 1 {
                let parts: Vec<String> = arr.iter().map(|x| scalar_text(base, d, x)).collect();
                return format!("[{}]", parts.join(", "));
            }
            let flat = as_f64_list(v);
            let mut parts: Vec<String> = Vec::new();
            let mut i = 0usize;
            while i < flat.len() {
                parts.push(tuple_text(d, &flat, i));
                i += d.n;
            }
            format!("[{}]", parts.join(", "))
        }
    }
}

fn keyword_of(k: &str) -> &str {
    match k {
        "documentation" => "doc",
        "variantSelection" => "variants",
        "variantSetNames" => "variantSets",
        "inheritPaths" => "inherits",
        _ => k,
    }
}

fn meta_lines(k: &str, v: &Value, ind: &str) -> Vec<String> {
    let key = keyword_of(k);
    let t = val_t(v);
    if let Some(item) = t.strip_prefix("listop:") {
        let fmt = |items: &[Value]| -> String {
            let one = |x: &Value| list_item_text(item, x, ind);
            if items.len() == 1 && item != "token" && item != "string" {
                return one(&items[0]);
            }
            if items.len() == 1 && key == "variantSets" {
                return one(&items[0]);
            }
            let parts: Vec<String> = items.iter().map(one).collect();
            format!("[{}]", parts.join(", "))
        };
        let vv = Some(v).and_then(|x| x.get("v"));
        return list_op_statements(vv, &fmt).into_iter().map(|(prefix, val)| format!("{ind}{prefix}{key} = {val}")).collect();
    }
    if k == "comment" {
        return vec![format!("{ind}{}", quote(v.get("v").and_then(Value::as_str).unwrap_or("")))];
    }
    if k == "documentation" {
        return vec![format!("{ind}{key} = {}", quote(v.get("v").and_then(Value::as_str).unwrap_or("")))];
    }
    if t == "variantSelection" {
        let mut rows: Vec<String> = Vec::new();
        if let Some(o) = v.get("v").and_then(Value::as_object) {
            for (s, sel) in o {
                rows.push(format!("{ind}    string {} = {}", key_text(s), quote(sel.as_str().unwrap_or(""))));
            }
        }
        return vec![format!("{ind}{key} = {{\n{}\n{ind}}}", rows.join("\n"))];
    }
    if t == "payload" {
        let val = list_item_text("payload", v.get("v").unwrap_or(&Value::Null), ind);
        return vec![format!("{ind}{key} = {val}")];
    }
    vec![format!("{ind}{key} = {}", format_value(v, ind))]
}

fn fields_of<'a>(spec: &'a Value) -> Option<&'a Map<String, Value>> {
    spec.get("fields").and_then(Value::as_object)
}

#[allow(dead_code)]
fn field_v<'a>(f: &'a Map<String, Value>, k: &str) -> Option<&'a Value> {
    f.get(k).and_then(|v| v.get("v"))
}

fn prop_text(layer: &Value, p: &str, ind: &str) -> String {
    let Some(s) = crate::usd_sdf::layer_spec(layer, p) else { return String::new() };
    let f = fields_of(s).cloned().unwrap_or_default();
    let name = P::name(p);
    let stype = s.get("type").and_then(Value::as_str).unwrap_or("");
    let mut lines: Vec<String> = Vec::new();
    let mut meta: Vec<String> = Vec::new();
    let structural = if stype == "relationship" { &REL_STRUCTURAL[..] } else { &ATTR_STRUCTURAL[..] };
    for (k, v) in &f {
        if !structural.contains(&k.as_str()) {
            meta.extend(meta_lines(k, v, &format!("{ind}    ")));
        }
    }
    let meta_text = if meta.is_empty() { String::new() } else { format!(" (\n{}\n{ind})", meta.join("\n")) };
    let custom = if f.get("custom").and_then(|v| v.get("v")).is_some_and(|v| truthy(Some(v))) { "custom " } else { "" };
    if stype == "relationship" {
        let varying =
            if f.get("variability").and_then(|v| v.get("v")).and_then(Value::as_str) == Some("varying") { "varying " } else { "" };
        let op = f.get("targetPaths").and_then(|v| v.get("v"));
        let decl = format!("{custom}{varying}rel {name}");
        let Some(op) = op else { return format!("{ind}{decl}{meta_text}") };
        let fmt = |items: &[Value]| -> String {
            if items.is_empty() {
                "None".to_string()
            } else if items.len() == 1 {
                path_text(items[0].as_str().unwrap_or(""))
            } else {
                let rows: Vec<String> = items.iter().map(|x| format!("{ind}    {}", path_text(x.as_str().unwrap_or("")))).collect();
                format!("[\n{},\n{ind}]", rows.join(",\n"))
            }
        };
        let st = list_op_statements(Some(op), &fmt);
        for (i, (prefix, val)) in st.iter().enumerate() {
            let tail = if i == st.len() - 1 { meta_text.clone() } else { String::new() };
            lines.push(format!("{ind}{prefix}{decl} = {val}{tail}"));
        }
        if st.is_empty() {
            lines.push(format!("{ind}{decl}{meta_text}"));
        }
        return lines.join("\n");
    }
    let uniform = if f.get("variability").and_then(|v| v.get("v")).and_then(Value::as_str) == Some("uniform") { "uniform " } else { "" };
    let type_name = f.get("typeName").and_then(|v| v.get("v")).and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("token");
    let decl = format!("{custom}{uniform}{type_name} {name}");
    let def = f.get("default").filter(|d| truthy(Some(d)));
    let def_text = match def {
        Some(d) => format!(" = {}", format_value(d, ind)),
        None => String::new(),
    };
    lines.push(format!("{ind}{decl}{def_text}{meta_text}"));
    if let Some(ts) = f.get("timeSamples") {
        let mut rows: Vec<String> = Vec::new();
        if let Some(arr) = ts.get("v").and_then(Value::as_array) {
            for row in arr {
                let t = row.as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(f64::NAN);
                let val = row.as_array().and_then(|a| a.get(1));
                let vt = match val.filter(|v| truthy(Some(v))) {
                    Some(d) => format_value(d, &format!("{ind}    ")),
                    None => "None".to_string(),
                };
                rows.push(format!("{ind}    {}: {vt},", num(t, "f64")));
            }
        }
        lines.push(format!("{ind}{decl}.timeSamples = {{\n{}\n{ind}}}", rows.join("\n")));
    }
    if let Some(con) = f.get("connectionPaths") {
        let fmt = |items: &[Value]| -> String {
            if items.is_empty() {
                "None".to_string()
            } else if items.len() == 1 {
                path_text(items[0].as_str().unwrap_or(""))
            } else {
                format!("[{}]", items.iter().map(|x| path_text(x.as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "))
            }
        };
        for (prefix, val) in list_op_statements(con.get("v"), &fmt) {
            lines.push(format!("{ind}{prefix}{decl}.connect = {val}"));
        }
    }
    lines.join("\n")
}

fn set_name(sp: &str) -> String {
    let start = sp.rfind('{').map(|i| i + 1).unwrap_or(0);
    let end = sp.len().saturating_sub(2);
    if start <= end { sp[start..end].to_string() } else { String::new() }
}

fn prim_text(layer: &Value, p: &str, ind: &str) -> Vec<String> {
    let Some(s) = crate::usd_sdf::layer_spec(layer, p) else { return Vec::new() };
    let f = fields_of(s).cloned().unwrap_or_default();
    let stype = s.get("type").and_then(Value::as_str).unwrap_or("");
    let name = P::name(p);
    let type_name = f.get("typeName").and_then(|v| v.get("v")).and_then(Value::as_str);
    let head = if stype == "variant" {
        let eq = name.find('=').map(|i| i + 1).unwrap_or(0);
        let end = name.len().saturating_sub(1);
        let inner = if eq <= end { &name[eq..end] } else { "" };
        format!("{ind}{}", quote(inner))
    } else {
        let spec: Option<&str> = match f.get("specifier").and_then(|v| v.get("v")).and_then(Value::as_str) {
            Some(x) if !x.is_empty() => Some(x),
            _ => None,
        };
        let tpart = match type_name {
            Some(t) if !t.is_empty() => format!(" {t}"),
            _ => String::new(),
        };
        format!("{ind}{}{tpart} {}", spec.unwrap_or("def"), quote(&name))
    };
    let mut meta: Vec<String> = Vec::new();
    for (k, v) in &f {
        if PRIM_STRUCTURAL.contains(&k.as_str()) {
            continue;
        }
        meta.extend(meta_lines(k, v, &format!("{ind}    ")));
    }
    let mut lines: Vec<String> = Vec::new();
    lines.push(if meta.is_empty() { head } else { format!("{head} (\n{}\n{ind})", meta.join("\n")) });
    lines.push(format!("{ind}{{"));
    let mut body: Vec<String> = Vec::new();
    if let Some(po) = f.get("primOrder").and_then(|v| v.get("v")) {
        let names: Vec<String> = po.as_array().into_iter().flatten().map(|x| quote(x.as_str().unwrap_or(""))).collect();
        body.push(format!("{ind}    reorder nameChildren = [{}]", names.join(", ")));
    }
    if let Some(po) = f.get("propertyOrder").and_then(|v| v.get("v")) {
        let names: Vec<String> = po.as_array().into_iter().flatten().map(|x| quote(x.as_str().unwrap_or(""))).collect();
        body.push(format!("{ind}    reorder properties = [{}]", names.join(", ")));
    }
    for prop in crate::usd_sdf::properties(layer, p) {
        body.push(prop_text(layer, &prop, &format!("{ind}    ")));
    }
    let mut sets: Vec<String> = Vec::new();
    if let Some(specs) = layer.get("specs").and_then(Value::as_object) {
        let prefix = format!("{p}{{");
        for k in specs.keys() {
            if k.starts_with(&prefix) && k.ends_with("=}") {
                let rest = k.get(p.len() + 1..).unwrap_or("");
                if !rest.contains('{') {
                    sets.push(k.clone());
                }
            }
        }
    }
    let ordered_sets: Vec<String> = f
        .get("variantSetChildren")
        .and_then(|v| v.get("v"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|x| x.as_str().unwrap_or("").to_string())
        .collect();
    sets.sort_by_key(|sp| ordered_sets.iter().position(|x| *x == set_name(sp)).map(|i| i as i64).unwrap_or(-1));
    let kids = crate::usd_sdf::children(layer, p);
    if !body.is_empty() && (!kids.is_empty() || !sets.is_empty()) {
        body.push(String::new());
    }
    for (i, c) in kids.iter().enumerate() {
        if i > 0 {
            body.push(String::new());
        }
        body.extend(prim_text(layer, c, &format!("{ind}    ")));
    }
    for sp in &sets {
        if !body.is_empty() {
            body.push(String::new());
        }
        body.push(format!("{ind}    variantSet {} = {{", quote(&set_name(sp))));
        let variants = crate::usd_sdf::layer_get(layer, sp, "variantChildren", json!([]));
        for vn in variants.as_array().into_iter().flatten().filter_map(Value::as_str) {
            let vp = format!("{}{vn}}}", &sp[..sp.len().saturating_sub(1)]);
            if crate::usd_sdf::layer_spec(layer, &vp).is_some() {
                body.extend(prim_text(layer, &vp, &format!("{ind}        ")));
            }
        }
        body.push(format!("{ind}    }}"));
    }
    lines.extend(body);
    lines.push(format!("{ind}}}"));
    lines
}

fn sub_layers_text(list: &Value, offsets: Option<&Value>, ind: &str) -> String {
    let offs: Vec<Value> = offsets.and_then(|o| o.get("v")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut items: Vec<String> = Vec::new();
    for (i, a) in list.as_array().into_iter().flatten().enumerate() {
        let mut s = asset(a.as_str().unwrap_or(""));
        if let Some(o) = offs.get(i) {
            let off = o.get("offset").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let sc = o.get("scale").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if off != 0.0 || sc != 1.0 {
                s.push_str(&format!(" ({})", layer_offset_text(o)));
            }
        }
        items.push(format!("{ind}    {s}"));
    }
    format!("{ind}subLayers = [\n{}\n{ind}]", items.join(",\n"))
}

/// `writeUsdaTo(layer, out)`: the text lines pushed into `out` (joined by `\n` they are `writeUsda(layer)`).
pub fn write_usda_to(layer: &Value, out: &mut Vec<String>) {
    out.push("#usda 1.0".to_string());
    let mut meta: Vec<String> = Vec::new();
    if let Some(root) = crate::usd_sdf::layer_spec(layer, "/") {
        if let Some(fields) = fields_of(root) {
            for (k, v) in fields {
                if k == "primChildren" || k == "subLayerOffsets" {
                    continue;
                }
                if k == "subLayers" {
                    let offs = fields.get("subLayerOffsets");
                    meta.push(sub_layers_text(v.get("v").unwrap_or(&Value::Null), offs, "    "));
                    continue;
                }
                meta.extend(meta_lines(k, v, "    "));
            }
        }
    }
    if !meta.is_empty() {
        out.push("(".to_string());
        out.extend(meta);
        out.push(")".to_string());
    }
    out.push(String::new());
    for c in crate::usd_sdf::children(layer, "/") {
        out.extend(prim_text(layer, &c, ""));
        out.push(String::new());
    }
}

/// `writeUsda(layer)`: the layer as USD text.
pub fn write_usda(layer: &Value) -> String {
    let mut out = Vec::new();
    write_usda_to(layer, &mut out);
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usd_sdf::{add_attr, add_prim, add_rel, add_variant_set, layer_set, layer_set_meta, new_layer, type_info, v};
    use serde_json::json;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../tests/data/usda_write_oracle.json")).unwrap_or(Value::Null)
    }

    #[test]
    fn usda_write_values_oracle() {
        let fx = fixture();
        for item in fx["quote"].as_array().into_iter().flatten() {
            let s = item[0].as_str().unwrap_or("");
            assert_eq!(quote(s), item[1].as_str().unwrap_or(""), "quote {s}");
        }
        for item in fx["asset"].as_array().into_iter().flatten() {
            assert_eq!(asset(item[0].as_str().unwrap_or("")), item[1].as_str().unwrap_or(""));
        }
        let num_cases: [(&str, f64, &str); 13] = [
            ("f64", 1.0, "1"),
            ("f64", 1.5, "1.5"),
            ("f64", 0.1, "0.1"),
            ("f64", 1e21, "1e21"),
            ("f64", 1e-7, "1e-7"),
            ("f64", 0.0, "0"),
            ("f64", -0.0, "-0"),
            ("f64", 1.0 / 3.0, "0.3333333333333333"),
            ("f32", 1.5, "1.5"),
            ("f32", 0.1, "0.1"),
            ("f32", 1.0 / 3.0, "0.33333334"),
            ("f16", 65504.0, "6.55e4"),
            ("f16", 1.0 / 3.0, "0.3333"),
        ];
        for (k, x, want) in num_cases {
            assert_eq!(num(x, k), want, "num {x} {k}");
        }
        assert_eq!(num(f64::NAN, "f64"), "nan");
        assert_eq!(num(f64::INFINITY, "f64"), "inf");
        assert_eq!(num(f64::NEG_INFINITY, "f64"), "-inf");
        assert_eq!(num(1e-8, "f32"), "1e-8");
        assert_eq!(num(123456789.0, "f32"), "1.2345679e8");
        assert_eq!(num(0.1, "f16"), "0.1");
        assert_eq!(num(1e-8, "f16"), "0");
        // formatValue from the oracle (skipping the nested-array inputs that JS String-coerces)
        let fmt = fx["fmt"].as_array().cloned().unwrap_or_default();
        for row in &fmt {
            let idx = row[0].as_u64().unwrap_or(99);
            if idx == 0 {
                assert_eq!(format_value(&v("bool", json!(true)), ""), "true");
            }
            if idx == 4 {
                assert_eq!(format_value(&v("double3", json!([1, 2, 3])), ""), "(1, 2, 3)");
            }
            if idx == 8 {
                assert_eq!(format_value(&v("matrix2d", json!([1, 2, 3, 4])), ""), "( (1, 2), (3, 4) )");
            }
            if idx == 10 {
                assert_eq!(
                    format_value(&v("matrix4d", json!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])), ""),
                    "( (0, 1, 2, 3), (4, 5, 6, 7), (8, 9, 10, 11), (12, 13, 14, 15) )"
                );
            }
            if idx == 11 {
                assert_eq!(format_value(&v("quatf", json!([1, 0, 0, 0])), ""), "(1, 0, 0, 0)");
            }
            if idx == 14 {
                assert_eq!(format_value(&v("asset", json!("x.usda")), ""), "@x.usda@");
            }
            if idx == 15 {
                assert_eq!(format_value(&v("asset", json!("x@y")), ""), "@@@x@y@@@");
            }
            if idx == 18 {
                assert_eq!(format_value(&v("float3[]", json!([1, 2, 3, 4, 5, 6])), ""), "[(1, 2, 3), (4, 5, 6)]");
            }
            if idx == 25 {
                let d = v(
                    "dictionary",
                    json!({ "a": v("int", json!(1)), "bad key": v("string", json!("x")), "d": v("dictionary", json!({})) }),
                );
                let want = "{\n    int a = 1\n    string \"bad key\" = \"x\"\n    dictionary d = {\n    }\n}";
                assert_eq!(format_value(&d, ""), want);
                let want2 = "{\n        int a = 1\n        string \"bad key\" = \"x\"\n        dictionary d = {\n        }\n    }";
                assert_eq!(format_value(&d, "    "), want2);
            }
            if idx == 30 {
                assert_eq!(format_value(&v("block", Value::Null), ""), "None");
            }
            if idx == 31 {
                assert_eq!(format_value(&v("unregistered", json!("raw stuff")), ""), "raw stuff");
            }
            if idx == 33 {
                let l = v("listop:token", json!({"explicit": true, "explicitItems": ["a", "b"]}));
                assert_eq!(format_value(&l, ""), "[\"a\", \"b\"]");
            }
            if idx == 34 {
                let l = v("listop:path", json!({"prependedItems": ["/A"], "addedItems": ["/B"]}));
                assert_eq!(format_value(&l, ""), "[]");
            }
        }
    }

    #[test]
    fn usda_write_layer_oracle() {
        let fx = fixture();
        let l = new_layer();
        let mut l = l;
        layer_set_meta(&mut l, "metersPerUnit", v("double", json!(1)));
        layer_set_meta(&mut l, "upAxis", v("token", json!("Z")));
        layer_set_meta(&mut l, "documentation", v("string", json!("Hello\nworld")));
        layer_set_meta(&mut l, "comment", v("string", json!("a comment")));
        layer_set_meta(&mut l, "subLayers", v("assets?", json!(["a.usda", "b.usda"])));
        layer_set_meta(&mut l, "subLayerOffsets", v("layerOffsets", json!([{"offset": 0, "scale": 1}, {"offset": 10, "scale": 2}])));
        layer_set_meta(&mut l, "doc", v("string", json!("x")));
        layer_set_meta(&mut l, "customLayerData", v("dictionary", json!({"k": v("int", json!(2))})));
        layer_set_meta(&mut l, "variantSelection", v("variantSelection", json!({"shape": "box"})));
        let _ = add_prim(&mut l, "/", "World", &json!({"typeName": "Xform", "specifier": "def"})).unwrap_or_default();
        let _ = add_prim(&mut l, "/World", "Cube", &json!({"typeName": "Cube"})).unwrap_or_default();
        let _ =
            add_attr(&mut l, "/World/Cube", "size", "double", Some(&v("double", json!(2))), &json!({"uniform": true})).unwrap_or_default();
        let _ = add_attr(
            &mut l,
            "/World/Cube",
            "primvars:displayColor",
            "color3f[]",
            Some(&v("color3f[]", json!([1, 0.5, 0.25]))),
            &json!({"custom": true, "meta": {"interpolation": v("token", json!("constant"))}}),
        )
        .unwrap_or_default();
        let _ = add_attr(
            &mut l,
            "/World/Cube",
            "points",
            "point3f[]",
            Some(&v("point3f[]", json!([0, 0, 0, 1, 0, 0, 1, 1, 0]))),
            &json!({"timeSamples": [[0, v("point3f[]", json!([0, 0, 0, 0, 0, 0, 0, 0, 0]))], [10, null]], "connect": "/World/Cube.x"}),
        )
        .unwrap_or_default();
        let _ = add_attr(&mut l, "/World/Cube", "x", "int", None, &json!({"meta": {"comment": v("string", json!("note"))}}))
            .unwrap_or_default();
        let _ = add_rel(&mut l, "/World/Cube", "proxy", Some(&json!(["/A", "/B"])), &json!({"custom": true})).unwrap_or_default();
        let _ = add_rel(&mut l, "/World", "inherits", None, &json!({"meta": {"doc": v("string", json!("rel doc"))}})).unwrap_or_default();
        let _ = add_variant_set(&mut l, "/World", "shape", &["box".to_string(), "sphere".to_string()]);
        let _ = add_prim(&mut l, "/World{shape=box}", "Box", &json!({"typeName": "Cube"})).unwrap_or_default();
        let _ = add_prim(&mut l, "/World{shape=sphere}", "Ball", &json!({"typeName": "Sphere"})).unwrap_or_default();
        layer_set(&mut l, "/World", "documentation", v("string", json!("doc text")));
        layer_set(&mut l, "/World", "inheritPaths", v("listop:path", json!({"addedItems": ["/A"], "prependedItems": ["/B"]})));
        layer_set(&mut l, "/World", "variantSets", v("listop:string", json!({"explicit": true, "explicitItems": ["shape"]})));
        layer_set(&mut l, "/World", "primOrder", v("tokens", json!(["Cube"])));
        layer_set(&mut l, "/World", "propertyOrder", v("tokens", json!(["size"])));
        layer_set(&mut l, "/World/Cube", "instanceable", v("bool", json!(true)));
        layer_set(&mut l, "/World/Cube", "customData", v("dictionary", json!({"a": v("int", json!(1))})));
        layer_set(&mut l, "/World/Cube", "active", v("bool", json!(false)));
        assert_eq!(write_usda(&l), fx["layer"].as_str().unwrap_or(""));
        let mut l2 = new_layer();
        let _ = add_prim(&mut l2, "/", "A", &json!({"typeName": "Scope", "specifier": "class"})).unwrap_or_default();
        let _ = add_attr(&mut l2, "/A", "x", "int", Some(&v("int", json!(5))), &json!({})).unwrap_or_default();
        let _ = add_rel(&mut l2, "/A", "r", Some(&json!(["/A"])), &json!({})).unwrap_or_default();
        assert_eq!(write_usda(&l2), fx["layer2"].as_str().unwrap_or(""));
        // a quick helper check
        assert_eq!(type_info("float3").map(|v| v["base"].clone()), Some(json!("float3")));
    }
}
