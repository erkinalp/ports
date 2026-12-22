//! pointcloud.js `loadE57` (the CivilCraft viewer's E57 load): `cc_civil::e57::decode_e57_native` feeding the viewer's
//! `Keeper` / `Bounds`, the reader's notes in the viewer's words, and the coordinate system from the file's
//! `coordinateMetadata` WKT through `crate::crs` (`crsFromPrj`). The browser Worker and the web-e57 fallback of
//! `readE57` are the page's; the native reader runs in-process here.

use std::collections::BTreeMap;

use cc_civil::e57::{E57_MAX_POINTS, E57Error, decode_e57_native};
use cc_civil::i18n::{self, F};
use cc_civil::js::{jnum, max};
use cc_civil::pointcloud::{Bounds, CloudRead, Keeper, finish, us_num};
use serde_json::{Map, Value, json};

use crate::raster::InFile;

type R<T> = Result<T, String>;

/// `E57_NOTES`: the reader's note codes and the catalog keys the viewer shows them with.
pub fn e57_note_key(code: &str) -> Option<&'static str> {
    Some(match code {
        "scans" => "pc.e57.scans",
        "invalid" => "pc.e57.invalid",
        "images" => "pc.e57.images",
        "intensity" => "pc.e57.intensity",
        _ => return None,
    })
}

/// The `loadE57` catch: the reader's failure in the viewer's words — `too_many`, `empty` (`pc.empty`), `load`
/// (`pc.e57.load`; an `unsupported` file would go to web-e57, which this build does not carry) and anything else
/// `pc.e57.bad`, all filled with the name, the detail, the point count and the 6,000,000-point cap.
fn fail_message(name: &str, e: &E57Error) -> String {
    let detail = e.detail.clone().unwrap_or_default();
    let count = us_num(e.n.unwrap_or(0.0));
    let cap = us_num(E57_MAX_POINTS as f64);
    let key = match e.code {
        "too_many" => "pc.e57.too_many",
        "empty" => "pc.empty",
        "load" => "pc.e57.load",
        "unsupported" => {
            return i18n::t(
                "pc.e57.load",
                &[
                    ("name", F::from(name)),
                    ("detail", F::from("web-e57 is not mapped")),
                    ("count", F::from(count.as_str())),
                    ("max", F::from(cap.as_str())),
                ],
            );
        }
        _ => "pc.e57.bad",
    };
    i18n::t(
        key,
        &[
            ("name", F::from(name)),
            ("detail", F::from(detail.as_str())),
            ("count", F::from(count.as_str())),
            ("max", F::from(cap.as_str())),
        ],
    )
}

/// `loadE57(file, info, { budget })`: the native read, then the keeper filled from its kept points (rate 1), the
/// bounds taken from the reader's own low / high corners, the info updated (the points read, no longer an estimate,
/// its colours / intensity, the scans and picture count under `e57`), the reader's notes mapped to their catalog
/// words, the `coordinateMetadata` WKT named through `crsFromPrj` (its code, CRS and name — or the `pc.e57.crs` note
/// when the system is not recognized), and `finish`.
pub fn load_e57(file: &InFile, info: &Value, budget: f64) -> R<CloudRead> {
    let name = file.name.as_str();
    let r = decode_e57_native(&file.bytes, budget, None).map_err(|e| fail_message(name, &e))?;
    let mut keep = Keeper::new(max(1.0, r.kept as f64), 1.0, r.rgb.is_some(), r.inten.is_some(), false);
    for k in 0..r.kept {
        keep.want();
        let x = r.xyz.get(k * 3).copied().unwrap_or(0.0);
        let y = r.xyz.get(k * 3 + 1).copied().unwrap_or(0.0);
        let z = r.xyz.get(k * 3 + 2).copied().unwrap_or(0.0);
        let (cr, cg, cb) = match &r.rgb {
            Some(rgb) => (
                f64::from(rgb.get(k * 3).copied().unwrap_or(0)),
                f64::from(rgb.get(k * 3 + 1).copied().unwrap_or(0)),
                f64::from(rgb.get(k * 3 + 2).copied().unwrap_or(0)),
            ),
            None => (0.0, 0.0, 0.0),
        };
        let i = r.inten.as_ref().and_then(|v| v.get(k)).copied().unwrap_or(0.0);
        keep.put(x, y, z, cr, cg, cb, i, 0.0);
    }
    let mut box_b = Bounds::new();
    box_b.min = r.min;
    box_b.max = r.max;
    let mut info_obj: Map<String, Value> = info.as_object().cloned().unwrap_or_default();
    info_obj.insert("count".into(), jnum(r.count));
    info_obj.insert("estimate".into(), json!(false));
    info_obj.insert("color".into(), json!(r.rgb.is_some()));
    info_obj.insert("intensity".into(), json!(r.inten.is_some()));
    info_obj.insert("e57".into(), json!({ "scans": r.scans, "images": jnum(r.images) }));
    let mut notes: Vec<Value> = info.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
    for n in &r.notes {
        let code = n.get("code").and_then(Value::as_str).unwrap_or("");
        let nv = n.get("n").and_then(Value::as_f64).unwrap_or(0.0);
        if let Some(key) = e57_note_key(code) {
            let cs = us_num(nv);
            notes.push(Value::String(i18n::t(key, &[("n", F::from(nv)), ("count", F::from(cs.as_str()))])));
        }
    }
    if let Some(wkt) = &r.crs {
        crate::crs::set_catalog();
        match crate::crs::crs_from_prj(wkt) {
            Ok(m) => {
                let nm = m
                    .matched
                    .map(|e| e.name.clone())
                    .or_else(|| m.crs.get("name").and_then(Value::as_str).map(|s| s.to_string()))
                    .unwrap_or_default();
                info_obj.insert("crs".into(), m.crs);
                info_obj.insert(
                    "code".into(),
                    match m.matched {
                        Some(e) => jnum(e.code),
                        None => Value::Null,
                    },
                );
                info_obj.insert("crsNote".into(), Value::String(nm));
            }
            Err(_) => notes.push(Value::String(i18n::t("pc.e57.crs", &[]))),
        }
    }
    let info_v = Value::Object(info_obj);
    Ok(finish(name, &info_v, &keep, &box_b, &BTreeMap::new(), r.count, &notes))
}
