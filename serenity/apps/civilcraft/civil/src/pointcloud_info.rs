//! pointcloud.js: the header / info parsers — `textInfo`, `plyInfo` and `pcdInfo` (their plain info object and the
//! en-US grouping live in the core module).

use crate::i18n::{self, F};
use crate::js::{jnum, len16, max, num_to_string, round};
use crate::pointcloud::{limits, numbers, plain_info, text_columns, us_num};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// `textInfo(file)`: the points text head (up to 65536 bytes) — the declaration line of a PTS file, the rows of x y z
/// numbers, the most common column count and its `text_columns`; the point count is estimated from the byte rate when
/// the file has no declaration. The size limits and an empty file are errors, with their message.
pub fn text_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let lim = limits();
    let text_bytes = lim["textBytes"].as_f64().unwrap_or(0.0);
    if size > text_bytes {
        let mb = round(size / 1048576.0);
        return Err(i18n::t("pc.too_big", &[("name", F::from(name)), ("mb", F::from(mb)), ("max", F::from(text_bytes / 1048576.0))]));
    }
    let h = &head[..head.len().min(65536)];
    let text = String::from_utf8_lossy(h).to_string();
    let mut lines: Vec<&str> = text.split('\n').collect();
    let n_lines = lines.len();
    for (i, l) in lines.iter_mut().enumerate() {
        if i + 1 < n_lines
            && let Some(st) = l.strip_suffix('\r')
        {
            *l = st;
        }
    }
    if size > 65536.0 {
        lines.pop();
    }
    let mut first = 0usize;
    let mut declared: Option<f64> = None;
    if let Some(one) = numbers(lines.first().copied().unwrap_or(""))
        && one.len() == 1
        && crate::js::is_integer(one[0])
    {
        declared = Some(one[0]);
        first = 1;
    }
    let mut rows = 0usize;
    let mut bytes = 0.0f64;
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for line in lines.iter().skip(first) {
        let Some(v) = numbers(line) else { continue };
        if v.len() < 3 {
            continue;
        }
        if let Some(e) = counts.iter_mut().find(|e| e.0 == v.len()) {
            e.1 += 1;
        } else {
            counts.push((v.len(), 1));
        }
        rows += 1;
        bytes += len16(line) as f64 + 1.0;
    }
    if rows == 0 {
        return Err(i18n::t("pc.text.none", &[("name", F::from(name))]));
    }
    let mut best = counts.first().copied().unwrap_or((0, 0));
    for &(k, c) in &counts {
        if c > best.1 {
            best = (k, c);
        }
    }
    let columns = text_columns(best.0);
    let estimate = declared.is_none();
    let count = match declared {
        Some(d) => d,
        None => max(rows as f64, round(size / max(8.0, bytes / rows as f64))),
    };
    let has = |k: &str| columns.get(k).and_then(Value::as_f64).is_some_and(|v| v >= 0.0);
    Ok(json!({
        "kind": "xyz", "name": name, "size": jnum(size), "count": jnum(count), "estimate": estimate,
        "min": null, "max": null, "color": has("rgb"), "intensity": has("i"), "classes": false,
        "crs": null, "code": null, "crsNote": i18n::t("las.crs.none", &[]), "unit": null, "zUnit": null,
        "notes": [], "las": null, "columns": columns
    }))
}

fn ply_type(s: &str) -> Option<&'static str> {
    Some(match s {
        "char" | "int8" => "Int8",
        "uchar" | "uint8" => "Uint8",
        "short" | "int16" => "Int16",
        "ushort" | "uint16" => "Uint16",
        "int" | "int32" => "Int32",
        "uint" | "uint32" => "Uint32",
        "float" | "float32" => "Float32",
        "double" | "float64" => "Float64",
        _ => return None,
    })
}

struct PlyProp {
    name: String,
    list: bool,
    count_type: Option<&'static str>,
    ty: &'static str,
}

struct PlyElement {
    name: String,
    count: f64,
    props: Vec<PlyProp>,
}

/// The end of the PLY header: `end_header[ \t]*\r?\n` — (index, length).
fn ply_header_end(text: &str) -> Option<(usize, usize)> {
    let mut from = 0usize;
    while let Some(rel) = text[from..].find("end_header") {
        let at = from + rel;
        let mut j = at + "end_header".len();
        let bytes = text.as_bytes();
        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
            j += 1;
        }
        if text[j..].starts_with("\r\n") {
            return Some((at, j + 2 - at));
        }
        if text[j..].starts_with('\n') {
            return Some((at, j + 1 - at));
        }
        from = at + 1;
    }
    None
}

/// `plyInfo(file)`: the PLY header (the text head, latin1) — the format, the elements and their properties (LIST
/// properties with their count and value types), the vertex element's x / y / z, colour and intensity columns, the
/// byte where the data starts, and a note when the file has elements after the vertices (faces). Errors carry their
/// message (`pc.ply.bad`, `pc.ply.type`, `pc.ply.no_vertex`).
pub fn ply_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let h = &head[..head.len().min(1048576)];
    let text: String = h.iter().map(|&b| char::from(b)).collect();
    let bad = |key: &str| -> String { i18n::t(key, &[("name", F::from(name))]) };
    let bad_type = |ty: &str| -> String { i18n::t("pc.ply.type", &[("name", F::from(name)), ("type", F::from(ty))]) };
    let Some((end_idx, end_len)) = ply_header_end(&text) else { return Err(bad("pc.ply.bad")) };
    if !(text.starts_with("ply\n") || text.starts_with("ply\r\n")) {
        return Err(bad("pc.ply.bad"));
    }
    let head_text = &text[..end_idx];
    let raw_lines: Vec<&str> = head_text.split('\n').collect();
    let nl = raw_lines.len();
    let lines: Vec<&str> = raw_lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let l = if i + 1 < nl { l.strip_suffix('\r').unwrap_or(l) } else { l };
            l.trim()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let mut format: Option<String> = None;
    let mut elements: Vec<PlyElement> = Vec::new();
    for l in lines.iter().skip(1) {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.first().copied() {
            Some("format") => format = w.get(1).map(|s| s.to_string()),
            Some("element") => {
                let count = w.get(2).map(|s| crate::js::str_to_number(s)).unwrap_or(f64::NAN);
                if !crate::js::is_integer(count) || count < 0.0 {
                    return Err(bad("pc.ply.bad"));
                }
                elements.push(PlyElement { name: w.get(1).map(|s| s.to_string()).unwrap_or_default(), count, props: Vec::new() });
            }
            Some("property") => {
                let Some(el) = elements.last_mut() else { return Err(bad("pc.ply.bad")) };
                if w.get(1).copied() == Some("list") {
                    let ct_tok = w.get(2).copied().unwrap_or("undefined");
                    let it_tok = w.get(3).copied().unwrap_or("undefined");
                    let ct = ply_type(ct_tok);
                    let it = ply_type(it_tok);
                    if ct.is_none() || it.is_none() {
                        return Err(bad_type(if ct.is_none() { ct_tok } else { it_tok }));
                    }
                    el.props.push(PlyProp {
                        name: w.get(4).map(|s| s.to_string()).unwrap_or_default(),
                        list: true,
                        count_type: ct,
                        ty: it.unwrap_or("Float32"),
                    });
                } else {
                    let ty_tok = w.get(1).copied().unwrap_or("undefined");
                    let ty = ply_type(ty_tok);
                    let Some(ty) = ty else { return Err(bad_type(ty_tok)) };
                    el.props.push(PlyProp { name: w.get(2).map(|s| s.to_string()).unwrap_or_default(), list: false, count_type: None, ty });
                }
            }
            _ => {}
        }
    }
    let fmt = format.unwrap_or_default();
    if !["ascii", "binary_little_endian", "binary_big_endian"].contains(&fmt.as_str()) {
        return Err(bad("pc.ply.bad"));
    }
    let vi = elements.iter().position(|e| e.name == "vertex").map_or(-1i64, |i| i as i64);
    let v = if vi >= 0 { elements.get(vi as usize) } else { None };
    let at = |n: &str| -> i64 {
        match v {
            Some(v) => v.props.iter().position(|p| !p.list && p.name.to_lowercase() == n).map_or(-1, |k| k as i64),
            None => -1,
        }
    };
    let xyz = [at("x"), at("y"), at("z")];
    if v.is_none() || xyz.iter().any(|k| *k < 0) {
        return Err(bad("pc.ply.no_vertex"));
    }
    let Some(v) = v else { return Err(bad("pc.ply.no_vertex")) };
    let color_names = [["red", "green", "blue"], ["r", "g", "b"], ["diffuse_red", "diffuse_green", "diffuse_blue"]];
    let rgb = color_names.iter().map(|names| names.map(&at)).find(|ks| ks.iter().all(|k| *k >= 0));
    let inten_names = ["intensity", "scalar_intensity", "reflectance", "scalar_reflectance", "i"];
    let inten = inten_names.iter().map(|n| at(n)).find(|k| *k >= 0).unwrap_or(-1);
    let mut info = plain_info(name, "ply", size);
    let faces: f64 = elements.iter().skip(vi as usize + 1).map(|e| e.count).sum();
    if faces != 0.0 {
        let count_s = us_num(faces);
        if let Some(notes) = info.get_mut("notes").and_then(Value::as_array_mut) {
            notes.push(Value::String(i18n::t("pc.ply.faces", &[("n", F::from(faces)), ("count", F::from(count_s.as_str()))])));
        }
    }
    let els: Vec<Value> = elements
        .iter()
        .map(|e| {
            let props: Vec<Value> = e
                .props
                .iter()
                .map(|p| {
                    if p.list {
                        json!({ "name": p.name, "list": true, "countType": p.count_type.unwrap_or(""), "type": p.ty })
                    } else {
                        json!({ "name": p.name, "list": false, "type": p.ty })
                    }
                })
                .collect();
            json!({ "name": e.name, "count": jnum(e.count), "props": props })
        })
        .collect();
    if let Some(o) = info.as_object_mut() {
        o.insert("count".into(), jnum(v.count));
        o.insert("color".into(), json!(rgb.is_some()));
        o.insert("intensity".into(), json!(inten >= 0));
        o.insert(
            "ply".into(),
            json!({
                "format": fmt,
                "little": fmt != "binary_big_endian",
                "elements": els,
                "vi": jnum(vi as f64),
                "xyz": xyz.iter().map(|k| jnum(*k as f64)).collect::<Vec<_>>(),
                "rgb": match rgb { Some(ks) => Value::Array(ks.iter().map(|k| jnum(*k as f64)).collect()), None => Value::Null },
                "inten": jnum(inten as f64),
                "start": jnum((end_idx + end_len) as f64)
            }),
        );
    }
    Ok(info)
}

/// `pcdInfo(file)`: the PCD header (the text head, latin1, up to 262144 bytes) — the FIELDS / SIZE / TYPE / COUNT
/// arrays, the point count (POINTS, else WIDTH × HEIGHT), the data encoding (ascii or binary; binary_compressed is
/// refused), the record stride and column offsets, x / y / z, the packed colour or r g b, the intensity column and the
/// view names; a note when VIEWPOINT is not the identity. Errors carry their message.
pub fn pcd_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let h = &head[..head.len().min(262144)];
    let text: String = h.iter().map(|&b| char::from(b)).collect();
    let bad = |key: &str| -> String { i18n::t(key, &[("name", F::from(name))]) };
    let mut hmap: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut start: i64 = -1;
    let mut pos = 0.0f64;
    for raw in text.split('\n') {
        let l = raw.strip_suffix('\r').unwrap_or(raw).trim();
        pos += len16(raw) as f64 + 1.0;
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let w: Vec<&str> = l.split_whitespace().collect();
        let key = w.first().map(|s| s.to_uppercase()).unwrap_or_default();
        let rest: Vec<String> = w.iter().skip(1).map(|s| s.to_string()).collect();
        hmap.insert(key.clone(), rest);
        if key == "DATA" {
            start = pos.floor() as i64;
            break;
        }
    }
    if start < 0 || !hmap.contains_key("FIELDS") {
        return Err(bad("pc.pcd.bad"));
    }
    let fields: Vec<String> = hmap.get("FIELDS").map(|v| v.iter().map(|s| s.to_lowercase()).collect()).unwrap_or_default();
    let n = fields.len();
    let size_v: Vec<f64> = match hmap.get("SIZE") {
        Some(v) => v.iter().map(|s| crate::js::str_to_number(s)).collect(),
        None => fields.iter().map(|_| 4.0).collect(),
    };
    let type_v: Vec<String> = match hmap.get("TYPE") {
        Some(v) => v.iter().map(|s| s.to_uppercase()).collect(),
        None => fields.iter().map(|_| "F".to_string()).collect(),
    };
    let count_v: Vec<f64> = match hmap.get("COUNT") {
        Some(v) => v.iter().map(|s| crate::js::str_to_number(s)).collect(),
        None => fields.iter().map(|_| 1.0).collect(),
    };
    let size_ok = |s: &f64| [1.0, 2.0, 4.0, 8.0].iter().any(|x| x == s);
    if size_v.len() != n
        || type_v.len() != n
        || count_v.len() != n
        || size_v.iter().any(|s| !size_ok(s))
        || type_v.iter().any(|s| !"FIU".contains(s.as_str()))
        || count_v.iter().any(|c| !(*c >= 1.0))
    {
        return Err(bad("pc.pcd.bad"));
    }
    let tok = |key: &str, idx: usize| -> Option<&String> { hmap.get(key).and_then(|v| v.get(idx)) };
    let width = tok("WIDTH", 0).map(|s| crate::js::str_to_number(s)).unwrap_or(f64::NAN);
    let height = tok("HEIGHT", 0).map(|s| crate::js::str_to_number(s)).unwrap_or(1.0);
    let points = match tok("POINTS", 0) {
        Some(s) => crate::js::str_to_number(s),
        None => width * height,
    };
    if !crate::js::is_integer(points) || points < 0.0 {
        return Err(bad("pc.pcd.bad"));
    }
    let data = tok("DATA", 0).map(|s| s.to_lowercase()).unwrap_or_default();
    if data == "binary_compressed" {
        return Err(bad("pc.pcd.compressed"));
    }
    if data != "ascii" && data != "binary" {
        return Err(bad("pc.pcd.bad"));
    }
    let f = |nm: &str| -> i64 {
        match fields.iter().position(|x| x == nm) {
            Some(k) if count_v.get(k).copied().unwrap_or(0.0) == 1.0 => k as i64,
            _ => -1,
        }
    };
    let xyz = [f("x"), f("y"), f("z")];
    if xyz.iter().any(|k| *k < 0) {
        return Err(bad("pc.pcd.no_xyz"));
    }
    let packed = if f("rgb") >= 0 { f("rgb") } else { f("rgba") };
    let split = [f("r"), f("g"), f("b")];
    let inten = if f("intensity") >= 0 { f("intensity") } else { f("i") };
    let mut offset: Vec<Value> = Vec::new();
    let mut column: Vec<Value> = Vec::new();
    let mut o = 0.0f64;
    let mut c = 0.0f64;
    for k in 0..n {
        offset.push(jnum(o));
        column.push(jnum(c));
        o += size_v.get(k).copied().unwrap_or(0.0) * count_v.get(k).copied().unwrap_or(0.0);
        c += count_v.get(k).copied().unwrap_or(0.0);
    }
    let mut info = plain_info(name, "pcd", size);
    let vp: Vec<f64> = hmap.get("VIEWPOINT").map(|v| v.iter().map(|s| crate::js::str_to_number(s)).collect()).unwrap_or_default();
    if vp.len() == 7 && vp.iter().map(|v| num_to_string(*v)).collect::<Vec<_>>().join(" ") != "0 0 0 1 0 0 0" {
        if let Some(notes) = info.get_mut("notes").and_then(Value::as_array_mut) {
            notes.push(Value::String(i18n::t("pc.pcd.viewpoint", &[])));
        }
    }
    let view: Vec<Value> = (0..n)
        .map(|k| {
            let ty = type_v.get(k).map(|s| s.as_str()).unwrap_or("F");
            let kind = if ty == "F" {
                "Float"
            } else if ty == "U" {
                "Uint"
            } else {
                "Int"
            };
            let bits = size_v.get(k).copied().unwrap_or(0.0) * 8.0;
            Value::String(format!("{kind}{}", crate::js::num_to_string(bits)))
        })
        .collect();
    let split_ok = split.iter().all(|k| *k >= 0);
    if let Some(ob) = info.as_object_mut() {
        ob.insert("count".into(), jnum(points));
        ob.insert("color".into(), json!(packed >= 0 || split_ok));
        ob.insert("intensity".into(), json!(inten >= 0));
        ob.insert(
            "pcd".into(),
            json!({
                "data": data, "start": jnum(start as f64), "stride": jnum(o), "columns": jnum(c),
                "fields": fields,
                "size": size_v.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
                "type": type_v,
                "count": count_v.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
                "offset": offset, "column": column,
                "xyz": xyz.iter().map(|k| jnum(*k as f64)).collect::<Vec<_>>(),
                "packed": jnum(packed as f64),
                "split": if split_ok { Value::Array(split.iter().map(|k| jnum(*k as f64)).collect()) } else { Value::Null },
                "inten": jnum(inten as f64),
                "view": view
            }),
        );
    }
    Ok(info)
}
