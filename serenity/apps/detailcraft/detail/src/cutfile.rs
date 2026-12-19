//! cutfile.js — DXF cutting files of plates (FX.852): the true outline at full size, one file per part mark. No DOM.
//!
//! `plateDxf(part)` → DXF R12 text, millimeters, origin at the lower left corner of the plate's box (the same
//! coordinates as its NC file). Layer OUTLINE: the outer contour as one closed POLYLINE (arcs as vertex bulges); layer
//! CUTOUTS: inner contours the same way; layer HOLES: one CIRCLE per round hole.
//! `cutFiles(built, marks)` → `[{ name, data }]` for every plate mark.

use crate::js::{num_to_string, round, string_of};
use crate::plate_shape::{outline_of, part_material, part_profile_b};
use serde_json::Value;

fn num(v: f64) -> String {
    let n = round(v * 1e6) / 1e6 + 0.0;
    if n.fract() == 0.0 { format!("{n:.1}") } else { num_to_string(n) }
}
fn g(out: &mut Vec<String>, code: i32, v: &str) {
    out.push(format!("{code:>3}"));
    out.push(v.to_string());
}
/// `plateDxf(part)`.
pub fn plate_dxf(part: &Value) -> String {
    let o = outline_of(part);
    let half = part_profile_b(part) / 2.0;
    let mut out: Vec<String> = Vec::new();
    g(&mut out, 0, "SECTION");
    g(&mut out, 2, "HEADER");
    g(&mut out, 9, "$ACADVER");
    g(&mut out, 1, "AC1009");
    g(&mut out, 9, "$INSUNITS");
    g(&mut out, 70, "4");
    g(&mut out, 0, "ENDSEC");
    g(&mut out, 0, "SECTION");
    g(&mut out, 2, "TABLES");
    g(&mut out, 0, "TABLE");
    g(&mut out, 2, "LTYPE");
    g(&mut out, 70, "1");
    g(&mut out, 0, "LTYPE");
    g(&mut out, 2, "CONTINUOUS");
    g(&mut out, 70, "0");
    g(&mut out, 3, "Solid line");
    g(&mut out, 72, "65");
    g(&mut out, 73, "0");
    g(&mut out, 40, "0.0");
    g(&mut out, 0, "ENDTAB");
    g(&mut out, 0, "TABLE");
    g(&mut out, 2, "LAYER");
    g(&mut out, 70, "3");
    for (name, colour) in [("OUTLINE", "7"), ("CUTOUTS", "3"), ("HOLES", "1")] {
        g(&mut out, 0, "LAYER");
        g(&mut out, 2, name);
        g(&mut out, 70, "0");
        g(&mut out, 62, colour);
        g(&mut out, 6, "CONTINUOUS");
    }
    g(&mut out, 0, "ENDTAB");
    g(&mut out, 0, "ENDSEC");
    g(&mut out, 0, "SECTION");
    g(&mut out, 2, "ENTITIES");
    let poly = |out: &mut Vec<String>, layer: &str, lp: &Value| {
        let pts = lp.as_array().cloned().unwrap_or_default();
        g(out, 0, "POLYLINE");
        g(out, 8, layer);
        g(out, 66, "1");
        g(out, 10, "0.0");
        g(out, 20, "0.0");
        g(out, 30, "0.0");
        g(out, 70, "1");
        for p in &pts {
            let a = p.as_array().cloned().unwrap_or_default();
            let x = a.first().and_then(Value::as_f64).unwrap_or(0.0);
            let y = a.get(1).and_then(Value::as_f64).unwrap_or(0.0);
            let b = a.get(2).and_then(Value::as_f64).unwrap_or(0.0);
            g(out, 0, "VERTEX");
            g(out, 8, layer);
            g(out, 10, &num(x));
            g(out, 20, &num(y + half));
            g(out, 30, "0.0");
            if b != 0.0 {
                g(out, 42, &num_to_string(b));
            }
        }
        g(out, 0, "SEQEND");
        g(out, 8, layer);
    };
    poly(&mut out, "OUTLINE", o.get("pts").unwrap_or(&Value::Null));
    if let Some(inner) = o.get("inner").and_then(Value::as_array) {
        for l in inner {
            poly(&mut out, "CUTOUTS", l);
        }
    }
    for h in part.get("holes").and_then(Value::as_array).into_iter().flatten() {
        let x = h.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let y = h.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let d = h.get("d").and_then(Value::as_f64).unwrap_or(0.0);
        g(&mut out, 0, "CIRCLE");
        g(&mut out, 8, "HOLES");
        g(&mut out, 10, &num(x));
        g(&mut out, 20, &num(y + half));
        g(&mut out, 30, "0.0");
        g(&mut out, 40, &num(d / 2.0));
    }
    g(&mut out, 0, "ENDSEC");
    g(&mut out, 0, "EOF");
    format!("{}\r\n", out.join("\r\n"))
}
fn safe(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '+' || c == '-' {
            if dash {
                out.push('-');
                dash = false;
            }
            out.push(c);
        } else {
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    crate::js::slice16(&trimmed, 30)
}
/// `cutFiles(built, marks)` where `built` has a `byId` object and `marks` has `parts` rows (`{mark, count, ids}`).
pub fn cut_files(built: &Value, marks: &Value) -> Vec<Value> {
    let mut files = Vec::new();
    for row in marks.get("parts").and_then(Value::as_array).into_iter().flatten() {
        let id = row.pointer("/ids/0").and_then(Value::as_str).unwrap_or("");
        let Some(part) = built.get("byId").and_then(|m| m.get(id)) else {
            continue;
        };
        let is_pl = part.pointer("/profile/kind").and_then(Value::as_str) == Some("PL");
        if !is_pl || part.get("type").and_then(Value::as_str) != Some("plate") {
            continue;
        }
        let mark = safe(&string_of(row.get("mark")));
        let t = safe(&string_of(part.pointer("/profile/t")));
        let mat = safe(&part_material(part));
        let count = string_of(row.get("count"));
        let pieces: Vec<String> = [mark, format!("t{t}"), mat, format!("x{count}")].into_iter().filter(|s| !s.is_empty()).collect();
        let name = format!("{}.dxf", pieces.join(" "));
        files.push(serde_json::json!({ "name": name, "data": plate_dxf(part) }));
    }
    files
}
