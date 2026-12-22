//! shading/texset.js (0.7 MT.3) — a set of texture pictures → a node material. No DOM. Ported from
//! `modelcraft-v0.14.0/app/shading/texset.js`: ROLES, role_of (by the usual words in a texture-set file name; packed maps
//! and previews left out; normal maps carry their convention), pick_maps (one file per role: an OpenGL normal before a
//! DirectX one, PNG before JPEG before WebP; gloss dropped when roughness is present) and texture_set_graph (Picture nodes
//! into the output: colour → base colour, roughness or 1 − gloss → roughness, metalness, a Normal map node, opacity,
//! emission, height → displacement, ao left unlinked).

use serde_json::{Map, Value, json};

use crate::shading_graph::{clean_graph, new_graph};
use crate::shading_nodes::{default_params, default_values};

pub const ROLES: [&str; 9] = ["color", "roughness", "gloss", "metalness", "normal", "height", "ao", "opacity", "emission"];

fn split_base(file_name: &str) -> &str {
    let bytes = file_name.as_bytes();
    let mut idx = 0usize;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\\' || *b == b'/' {
            idx = i + 1;
        }
    }
    &file_name[idx..]
}
fn is_picture(base: &str) -> bool {
    let lower = base.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".webp")
}
fn strip_ext(base: &str) -> String {
    if let Some(dot) = base.rfind('.') {
        let rest = &base[dot + 1..];
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return base[..dot].to_string();
        }
    }
    base.to_string()
}
/// Lowercase, runs of `_ - .` turned into one space.
fn norm(s: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in s.chars() {
        if c == '_' || c == '-' || c == '.' {
            if !in_run {
                out.push(' ');
                in_run = true;
            }
        } else {
            in_run = false;
            out.extend(c.to_lowercase());
        }
    }
    out
}
/// `(^|[^a-z])tok([^a-z]|$)`: the token appears with no lowercase letter either side.
fn word_is(chars: &[char], tok: &str) -> bool {
    let t: Vec<char> = tok.chars().collect();
    if t.is_empty() || chars.len() < t.len() {
        return false;
    }
    for i in 0..=chars.len() - t.len() {
        if chars[i..i + t.len()] == t[..] {
            let before = i == 0 || !chars[i - 1].is_ascii_lowercase();
            let after = i + t.len() == chars.len() || !chars[i + t.len()].is_ascii_lowercase();
            if before && after {
                return true;
            }
        }
    }
    false
}

/// `roleOf(fileName)` → {role, convention?} | null: the role by the usual words in texture-set file names.
pub fn role_of(file_name: &str) -> Option<Value> {
    let base = split_base(file_name);
    if !is_picture(base) {
        return None;
    }
    let s = norm(&strip_ext(base));
    let ch: Vec<char> = s.chars().collect();
    let has = |sub: &str| s.contains(sub);
    let word = |tok: &str| word_is(&ch, tok);
    // packed maps and previews are left out
    for tok in ["arm", "orm", "rma", "mra", "packed", "preview", "thumb", "thumbnail", "render", "sphere"] {
        if word(tok) {
            return None;
        }
    }
    if has("normal") || word("nor") || word("norm") || has("nrm") {
        let directx = ["normal", "nor", "nrm"]
            .iter()
            .any(|w| has(&format!("{w}dx")) || has(&format!("{w} dx")) || has(&format!("{w}directx")) || has(&format!("{w} directx")))
            || word("dx")
            || word("directx");
        return Some(json!({"role": "normal", "convention": if directx { "directx" } else { "opengl" }}));
    }
    if has("rough") {
        return Some(json!({"role": "roughness"}));
    }
    if has("gloss") || has("smooth") {
        return Some(json!({"role": "gloss"}));
    }
    if has("metal") {
        return Some(json!({"role": "metalness"}));
    }
    if word("ao") || has("ambientocclusion") || has("ambient occlusion") || has("occlusion") {
        return Some(json!({"role": "ao"}));
    }
    if has("height") || has("displacement") || word("disp") || has("bump") {
        return Some(json!({"role": "height"}));
    }
    if has("opacity") || has("alpha") || word("mask") || has("cutout") {
        return Some(json!({"role": "opacity"}));
    }
    if has("emissive") || has("emission") || word("emit") {
        return Some(json!({"role": "emission"}));
    }
    if has("albedo")
        || has("basecolor")
        || has("base color")
        || has("basecolour")
        || has("base colour")
        || has("diff")
        || word("color")
        || word("colour")
        || word("col")
    {
        return Some(json!({"role": "color"}));
    }
    None
}

/// One file per role: an OpenGL normal before a DirectX one, then PNG before JPEG before WebP.
fn score(n: &str, r: &Value) -> i64 {
    let lower = n.to_ascii_lowercase();
    let kind = if lower.ends_with(".png") {
        0
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        1
    } else {
        2
    };
    (if r.get("convention").and_then(|v| v.as_str()) == Some("directx") { 10 } else { 0 }) + kind
}

/// `pickMaps(names)` → {maps: {role: name}, skipped: [name], convention}.
pub fn pick_maps(names: &[String]) -> Value {
    let mut maps: Vec<(String, String)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut convention = "opengl".to_string();
    for n in names {
        let Some(r) = role_of(n) else {
            skipped.push(n.clone());
            continue;
        };
        let role = r.get("role").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let old = maps.iter().position(|(k, _)| *k == role).map(|i| maps[i].1.clone());
        if let Some(old_name) = &old {
            let old_r = role_of(old_name).unwrap_or(Value::Null);
            if score(old_name, &old_r) <= score(n, &r) {
                skipped.push(n.clone());
                continue;
            }
            skipped.push(old_name.clone());
            if let Some(i) = maps.iter().position(|(k, _)| *k == role) {
                maps[i].1 = n.clone();
            }
        } else {
            maps.push((role.clone(), n.clone()));
        }
        if role == "normal" {
            convention = r.get("convention").and_then(|v| v.as_str()).unwrap_or("opengl").to_string();
        }
    }
    let gloss_pos = maps.iter().position(|(k, _)| k == "gloss");
    if gloss_pos.is_some() && maps.iter().any(|(k, _)| k == "roughness") {
        let i = gloss_pos.unwrap();
        skipped.push(maps[i].1.clone());
        maps.remove(i);
    }
    let mut m = Map::new();
    for (k, v) in maps {
        m.insert(k, json!(v));
    }
    json!({"maps": Value::Object(m), "skipped": skipped, "convention": convention})
}

fn pic(nodes: &mut Vec<Value>, id: &mut i64, y: &mut f64, role: &str, space: &str, key: &dyn Fn(&str) -> String) -> i64 {
    let nid = *id;
    *id += 1;
    let mut params = default_params("image");
    if let Some(m) = params.as_object_mut() {
        m.insert("image".to_string(), json!(key(role)));
        m.insert("space".to_string(), json!(space));
    }
    nodes.push(json!({"id": nid, "type": "image", "x": 40, "y": *y, "values": default_values("image"), "params": params}));
    *y += 210.0;
    nid
}
fn link(links: &mut Vec<Value>, a: i64, o: &str, b: i64, i: &str) {
    links.push(json!({"from": [a, o], "to": [b, i]}));
}

/// `textureSetGraph(maps, {name, size, convention, key})` → a cleaned graph.
pub fn texture_set_graph(maps: &Value, name: &str, size: [f64; 2], convention: &str, key: &dyn Fn(&str) -> String) -> Value {
    let g0 = new_graph(name);
    let (format, version, gname) = (g0["format"].clone(), g0["version"].clone(), g0["name"].clone());
    let mut nodes: Vec<Value> = g0["nodes"].as_array().cloned().unwrap_or_default();
    let mut links: Vec<Value> = Vec::new();
    if let Some(out) = nodes.first_mut().and_then(|n| n.as_object_mut()) {
        out.insert("x".to_string(), json!(620));
        out.insert("y".to_string(), json!(20));
        if let Some(params) = out.get_mut("params").and_then(|p| p.as_object_mut()) {
            params.insert("width".to_string(), json!(size[0]));
            params.insert("height".to_string(), json!(size[1]));
            params.insert("mapping".to_string(), json!("uv"));
            params.insert("displacement_scale".to_string(), json!(0));
        }
    }
    let mget = |role: &str| -> Option<String> { maps.get(role).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()) };
    let mut id = 2i64;
    let mut y = 20.0_f64;
    if mget("color").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "color", "color", key);
        link(&mut links, p, "color", 1, "base_color");
    }
    if mget("roughness").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "roughness", "data", key);
        link(&mut links, p, "color", 1, "specular_roughness");
    } else if mget("gloss").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "gloss", "data", key);
        let inv = id;
        id += 1;
        let mut params = default_params("math");
        if let Some(m) = params.as_object_mut() {
            m.insert("op".to_string(), json!("oneminus"));
        }
        nodes.push(json!({"id": inv, "type": "math", "x": 330, "y": y - 210.0, "values": default_values("math"), "params": params}));
        link(&mut links, p, "color", inv, "a");
        link(&mut links, inv, "value", 1, "specular_roughness");
    }
    if mget("metalness").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "metalness", "data", key);
        link(&mut links, p, "color", 1, "base_metalness");
    }
    if mget("normal").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "normal", "data", key);
        let nm = id;
        id += 1;
        let mut params = default_params("normalmap");
        if let Some(m) = params.as_object_mut() {
            m.insert("convention".to_string(), json!(convention));
        }
        nodes.push(
            json!({"id": nm, "type": "normalmap", "x": 330, "y": y - 210.0, "values": default_values("normalmap"), "params": params}),
        );
        link(&mut links, p, "color", nm, "color");
        link(&mut links, nm, "normal", 1, "normal");
    }
    if mget("opacity").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "opacity", "data", key);
        link(&mut links, p, "color", 1, "geometry_opacity");
    }
    if mget("emission").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "emission", "color", key);
        link(&mut links, p, "color", 1, "emission_color");
        if let Some(vals) = nodes.first_mut().and_then(|n| n.get_mut("values")).and_then(|v| v.as_object_mut()) {
            vals.insert("emission_luminance".to_string(), json!(100));
        }
    }
    if mget("height").is_some() {
        let p = pic(&mut nodes, &mut id, &mut y, "height", "data", key);
        link(&mut links, p, "color", 1, "displacement");
    }
    if mget("ao").is_some() {
        pic(&mut nodes, &mut id, &mut y, "ao", "data", key); // not linked: occlusion is worked out; wear can read it
    }
    let g = json!({"format": format, "version": version, "name": gname, "nodes": nodes, "links": links});
    clean_graph(Some(&g)).graph
}
