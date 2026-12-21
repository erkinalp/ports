//! pointcloud.js `lasInfo` and `scanLas` for the CivilCraft viewer: the LAS / LAZ info object and the point records
//! decoded into the viewer's `Keeper` / `Bounds` (intensity, class and colour included) over `crate::las` — the one
//! LAS reader in the tree. `load_cloud_any` is `loadCloud` for every kind: LAS / LAZ here, E57 through
//! `crate::cloud_e57`, text / PLY / PCD / PTX through `cc_civil::pointcloud::load_cloud`.

use std::collections::BTreeMap;

use cc_civil::i18n::{self, F};
use cc_civil::js::{J, jnum, max, min, round};
use cc_civil::pointcloud::{Bounds, CloudRead, Keeper, finish, limits, load_cloud};
use serde_json::{Value, json};

use crate::las::{self, Header};
use crate::raster::InFile;

type R<T> = Result<T, String>;

/// `COLOR_AT`: the point formats that carry an RGB triple, and its byte offset in the record (the others: none).
pub fn color_at(fmt: u32) -> Option<usize> {
    match fmt {
        2 => Some(20),
        3 | 5 => Some(28),
        7 | 8 | 10 => Some(30),
        _ => None,
    }
}

/// `lasInfo(file)`: the info of a LAS / LAZ cloud — the 2000 MB limit, the header's fields (kind `las` or `laz`, the
/// count it lists — compressed: the point count, raw: the points available —, the bounds, the format, the version,
/// colours when the format carries RGB, intensity and classes always), the coordinate system and its unit (a degree
/// system is noted and leaves the unit unset), the notes, the header JSON as `las` and `columns` null.
pub fn las_info(file: &InFile) -> R<Value> {
    let name = file.name.as_str();
    let size = file.bytes.len() as f64;
    let lim = limits();
    let file_bytes = lim["fileBytes"].as_f64().unwrap_or(0.0);
    if size > file_bytes {
        let mb = round(size / 1048576.0);
        return Err(i18n::t("pc.too_big", &[("name", F::from(name)), ("mb", F::from(mb)), ("max", F::from(file_bytes / 1048576.0))]));
    }
    let h = las::read_las_header_lenient(file)?;
    if h.compressed && size > 1024.0 * 1048576.0 {
        let mb = round(size / 1048576.0);
        return Err(i18n::t("pc.laz_too_big", &[("name", F::from(name)), ("mb", F::from(mb))]));
    }
    let crs_unit = h.crs.get("unit").and_then(Value::as_str).filter(|s| !s.is_empty()).map(|s| s.to_string());
    let xy_unit = crs_unit.clone().filter(|u| u != "deg");
    let mut notes: Vec<Value> = h.notes.iter().map(|n| Value::String(n.clone())).collect();
    if crs_unit.as_deref() == Some("deg") {
        notes.push(Value::String(i18n::t("pc.degrees", &[])));
    }
    let color = h.format == h.format.floor() && h.format >= 0.0 && color_at(h.format as u32).is_some();
    let z_unit = h.z_unit.map(|s| s.to_string()).or_else(|| xy_unit.clone());
    let count = if h.compressed { h.count } else { h.available };
    Ok(json!({
        "kind": if h.compressed { "laz" } else { "las" },
        "name": name,
        "size": jnum(size),
        "count": jnum(count),
        "estimate": false,
        "min": h.min.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
        "max": h.max.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
        "color": color,
        "intensity": true,
        "classes": true,
        "crs": h.crs.clone(),
        "code": match h.code { Some(c) => jnum(c), None => Value::Null },
        "crsNote": match &h.crs_note { Some(s) => Value::String(s.clone()), None => Value::Null },
        "unit": xy_unit.map_or(Value::Null, Value::String),
        "zUnit": z_unit.map_or(Value::Null, Value::String),
        "notes": notes,
        "las": h.j(),
        "columns": null,
        "version": h.version,
        "format": jnum(h.format)
    }))
}

/// `scanLas(file, info, keep, box, classCounts, notes)`: the records of a LAS (or LAZ) file through `las::scan_records`,
/// decoded as pointcloud.js `recordDecoder` does — x y z from the scaled int32 triples, the class at byte 16 for the
/// extended formats (6+) or byte 15 in its low five bits, the intensity (uint16 at 12), the RGB triple (uint16 at the
/// format's colour offset when the record is long enough, else zero); every point goes into the bounds and its class
/// into the counts; the keeper (with the keep rate) decides what is kept. Returns the records read; the decoder's
/// notes (a LAZ stream that stops) are added to `notes`.
pub fn scan_las(
    file: &InFile,
    info: &Value,
    keep: &mut Keeper,
    bounds: &mut Bounds,
    class_counts: &mut BTreeMap<u32, f64>,
    notes: &mut Vec<Value>,
) -> R<f64> {
    let _ = info;
    let h: Header = las::read_las_header_lenient(file)?;
    let l = h.record_length as usize;
    let ext = h.format >= 6.0;
    let ca = if h.format == h.format.floor() && h.format >= 0.0 { color_at(h.format as u32) } else { None };
    let color_ok = ca.is_some_and(|o| o + 6 <= l);
    let mut local_notes: Vec<String> = Vec::new();
    let r = las::scan_records(file, &h, &mut local_notes, &mut |rec: &[u8]| -> R<()> {
        let g = |o: usize, n: usize| -> R<&[u8]> {
            rec.get(o..o + n).ok_or_else(|| "Offset is outside the bounds of the DataView".to_string())
        };
        let i32_at = |o: usize| -> R<f64> {
            let s = g(o, 4)?;
            Ok(f64::from(i32::from_le_bytes([s[0], s[1], s[2], s[3]])))
        };
        let u16_at = |o: usize| -> R<f64> {
            let s = g(o, 2)?;
            Ok(f64::from(u16::from_le_bytes([s[0], s[1]])))
        };
        let u8_at = |o: usize| -> R<f64> {
            let s = g(o, 1)?;
            Ok(f64::from(s[0]))
        };
        let x = i32_at(0)? * h.scale[0] + h.offset[0];
        let y = i32_at(4)? * h.scale[1] + h.offset[1];
        let z = i32_at(8)? * h.scale[2] + h.offset[2];
        let c = if ext { u8_at(16)? } else { u8_at(15)? % 32.0 };
        bounds.add(x, y, z);
        *class_counts.entry(c as u32).or_insert(0.0) += 1.0;
        if !keep.want() {
            return Ok(());
        }
        let i = u16_at(12)?;
        if color_ok {
            let o = ca.unwrap_or(0);
            keep.put(x, y, z, u16_at(o)?, u16_at(o + 2)?, u16_at(o + 4)?, i, c);
        } else {
            keep.put(x, y, z, 0.0, 0.0, 0.0, i, c);
        }
        Ok(())
    });
    let read = r?;
    for n in local_notes {
        notes.push(Value::String(n));
    }
    Ok(read)
}

/// `loadCloud(file, info, { budget })` for every kind: the LAS / LAZ kinds here (the budget clamped to 1000..20,000,000,
/// the keep rate, the keeper with the info's flags, the bounds, the class counts, the notes, the `pc.empty` error,
/// `finish`); E57 through `crate::cloud_e57::load_e57`; the others through `cc_civil::pointcloud::load_cloud`
/// (text / PLY / PCD / PTX).
pub fn load_cloud_any(file: &InFile, info: &Value, budget: f64) -> R<CloudRead> {
    let kind = info.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "e57" {
        let cap = limits().get("budget").and_then(Value::as_f64).unwrap_or(0.0);
        let budget = max(1000.0, min(cap, budget.floor()));
        return crate::cloud_e57::load_e57(file, info, budget);
    }
    if kind != "las" && kind != "laz" {
        return load_cloud(&file.name, &file.bytes, info, budget);
    }
    let cap = limits().get("budget").and_then(Value::as_f64).unwrap_or(0.0);
    let budget = max(1000.0, min(cap, budget.floor()));
    let count = info.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    let rate = if count > 0.0 { budget / count } else { 1.0 };
    let flag = |k: &str| info.get(k).and_then(Value::as_bool).unwrap_or(false);
    let mut keep = Keeper::new(budget, rate, flag("color"), flag("intensity"), flag("classes"));
    let mut bounds = Bounds::new();
    let mut class_counts: BTreeMap<u32, f64> = BTreeMap::new();
    let mut notes: Vec<Value> = info.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
    let read = scan_las(file, info, &mut keep, &mut bounds, &mut class_counts, &mut notes)?;
    if keep.n == 0 {
        return Err(i18n::t("pc.empty", &[("name", F::from(file.name.as_str()))]));
    }
    Ok(finish(&file.name, info, &keep, &bounds, &class_counts, read, &notes))
}
