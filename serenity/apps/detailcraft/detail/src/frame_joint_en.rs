//! frame-joint-en.js — EN 1993-1-8 joint resistances (0.13 FX.745): bolts, plates at the joint, welds, column bases.
//! Units mm, N, MPa, N·mm. Every function names the clause and the JRC printed page. Connection checks and the
//! connection descriptions (checkConnection/sheartab/headerPlate/baseplate/gusset) follow in the next slice.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines)]

use crate::frame_design::clean_steel_na;
use crate::js::num;
use serde_json::{Map, Value, json};

pub const EDITION: &str = "EN 1993-1-8:2005+AC:2009 as reprinted in JRC EUR 27346 EN (2015), chapter 2";
pub const SOURCE: &str = "JRC EUR 27346 EN (2015), F. Wald, chapter 2 Bolts, welds, column base";
const SQRT3: f64 = 1.7320508075688772;
fn gm(na: &Value, k: &str) -> f64 {
    na.get(k).and_then(Value::as_f64).unwrap_or(1.0)
}
fn val(o: &Value, k: &str) -> f64 {
    num(o.get(k))
}
pub fn bolt_table() -> Value {
    json!({ "4.6": [240, 400], "4.8": [320, 400], "5.6": [300, 500], "5.8": [400, 500], "6.8": [480, 600], "8.8": [640, 800], "10.9": [900, 1000] })
}
/// `cleanJointNA(x)`: the steel National Annex plus gammaC and betaJ.
pub fn clean_joint_na(x: Option<&Value>) -> Value {
    clean_steel_na(x)
}
/// `boltClass(name)` → `{ name, fyb, fub, alphaV }` or null.
pub fn bolt_class(name: &str) -> Option<Value> {
    let k = name.trim();
    let row = bolt_table().get(k)?.as_array()?.clone();
    let fyb = row.first()?.as_f64()?;
    let fub = row.get(1)?.as_f64()?;
    if let Some((a, _b)) = k.split_once('.')
        && let Ok(da) = a.parse::<f64>()
        && (da * 100.0 - fub).abs() > 1e-9
    {
        return None;
    }
    let alpha = if ["4.6", "5.6", "8.8"].contains(&k) { 0.6 } else { 0.5 };
    Some(json!({ "name": k, "fyb": fyb, "fub": fub, "alphaV": alpha }))
}
/// `boltStressArea(d)` (ISO 898-1 form, whole mm²) or null.
pub fn bolt_stress_area(d: f64) -> Option<f64> {
    let pitches = [
        (6.0, 1.0),
        (8.0, 1.25),
        (10.0, 1.5),
        (12.0, 1.75),
        (14.0, 2.0),
        (16.0, 2.0),
        (18.0, 2.5),
        (20.0, 2.5),
        (22.0, 2.5),
        (24.0, 3.0),
        (27.0, 3.0),
        (30.0, 3.5),
        (33.0, 3.5),
        (36.0, 4.0),
    ];
    let p = pitches.iter().find(|(k, _)| (*k - d).abs() < 1e-9).map(|(_, p)| *p)?;
    let d2 = d - 0.649519 * p;
    let d3 = d - 1.226869 * p;
    Some((std::f64::consts::PI / 4.0 * ((d2 + d3) / 2.0).powi(2)).round())
}
/// `boltShear({ cls, A, planes, alphaV, unthreaded }, na)`.
pub fn bolt_shear(cls: &Value, a: f64, planes: f64, alpha_v: Option<f64>, unthreaded: bool, na: &Value) -> Value {
    let av = alpha_v.unwrap_or(if unthreaded { 0.6 } else { cls.get("alphaV").and_then(Value::as_f64).unwrap_or(0.5) });
    json!({
        "FvRd": planes * av * a * cls.get("fub").and_then(Value::as_f64).unwrap_or(0.0) / gm(na, "gammaM2"),
        "alphaV": av, "clause": "EN 1993-1-8 Table 3.4, JRC Table 2.4", "page": 90
    })
}
/// `boltBearing(o, na)`.
pub fn bolt_bearing(o: &Value, na: &Value) -> Value {
    let d = val(o, "d");
    let d0 = val(o, "d0");
    let t = val(o, "t");
    let fu = val(o, "fu");
    let fub = val(o, "fub");
    let opt = |k: &str| o.get(k).and_then(Value::as_f64);
    let (e1, p1, e2, p2) = (opt("e1"), opt("p1"), opt("e2"), opt("p2"));
    let conservative = o.get("conservative").is_none_or(|v| v.as_bool() != Some(false));
    let position = o.get("position").and_then(Value::as_str).unwrap_or("end");
    let mut terms = vec![fub / fu, 1.0];
    if conservative {
        if let Some(e) = e1 {
            terms.push(e / (3.0 * d0));
        }
        if let Some(p) = p1 {
            terms.push(p / (3.0 * d0) - 0.25);
        }
    } else if position == "end" {
        if let Some(e) = e1 {
            terms.push(e / (3.0 * d0));
        }
    } else if let Some(p) = p1 {
        terms.push(p / (3.0 * d0) - 0.25);
    }
    let ab = (terms.iter().copied().fold(f64::INFINITY, f64::min) * 1000.0 + 1e-9).floor() / 1000.0;
    let mut k1s = vec![2.5];
    if let Some(e) = e2 {
        k1s.push(2.8 * e / d0 - 1.7);
    }
    if let Some(p) = p2 {
        k1s.push(1.4 * p / d0 - 1.7);
    }
    let k1 = k1s.iter().copied().fold(f64::INFINITY, f64::min);
    json!({
        "FbRd": (k1 * ab * fu * d * t / gm(na, "gammaM2")).max(0.0), "k1": k1, "alphaB": ab,
        "clause": "EN 1993-1-8 Table 3.4, JRC Table 2.4", "page": 90
    })
}
/// `boltTension({ cls|As, k2 }, na)`.
pub fn bolt_tension(cls: &Value, a_s: f64, k2: f64, na: &Value) -> Value {
    json!({
        "FtRd": k2 * a_s * cls.get("fub").and_then(Value::as_f64).unwrap_or(0.0) / gm(na, "gammaM2"),
        "clause": "EN 1993-1-8 Table 3.4, JRC Table 2.4", "page": 90
    })
}
/// `boltPunching({ dm, tp, fu }, na)`.
pub fn bolt_punching(dm: f64, tp: f64, fu: f64, na: &Value) -> Value {
    json!({
        "BpRd": 0.6 * std::f64::consts::PI * dm * tp * fu / gm(na, "gammaM2"),
        "clause": "EN 1993-1-8 Table 3.4, JRC Table 2.4", "page": 90
    })
}
/// `boltCombined({ FvEd, FvRd, FtEd, FtRd })`.
pub fn bolt_combined(fv_ed: f64, fv_rd: f64, ft_ed: f64, ft_rd: f64) -> Value {
    json!({
        "ratio": fv_ed / fv_rd + ft_ed / (1.4 * ft_rd),
        "clause": "EN 1993-1-8 Table 3.4, JRC Table 2.4", "page": 90
    })
}
/// `netSection({ Anet, fu }, na)`.
pub fn net_section(anet: f64, fu: f64, na: &Value) -> Value {
    json!({ "NuRd": 0.9 * anet * fu / gm(na, "gammaM2"), "clause": "EN 1993-1-1 (6.7), JRC p. 95", "page": 95 })
}
/// `blockTearing({ Ant, Anv, fu, fy }, na)`.
pub fn block_tearing(ant: f64, anv: f64, fu: f64, fy: f64, na: &Value) -> Value {
    let shear = fy * anv / (SQRT3 * gm(na, "gammaM0"));
    json!({
        "Veff2Rd": 0.5 * fu * ant / gm(na, "gammaM2") + shear,
        "Veff1Rd": fu * ant / gm(na, "gammaM2") + shear,
        "unverifiedVeff1": true, "clause": "EN 1993-1-8 §3.10.2 (Veff,2), JRC pp. 107-108", "page": 107
    })
}
/// `plateShear({ Av, fy }, na)`.
pub fn plate_shear(av: f64, fy: f64, na: &Value) -> Value {
    json!({ "VplRd": av * fy / (SQRT3 * gm(na, "gammaM0")), "clause": "EN 1993-1-1 (6.18), JRC pp. 104, 108", "page": 108 })
}
/// `plateBending({ t, h, fy }, na)`.
pub fn plate_bending(t: f64, h: f64, fy: f64, na: &Value) -> Value {
    json!({ "MelRd": t * h * h / 6.0 * fy / gm(na, "gammaM0"), "clause": "EN 1993-1-1 (6.13), JRC p. 108", "page": 108 })
}
/// `filletCapacity({ a, L, grade, fu, betaW, tmax }, na)`: through frame-weld segmentChecks (simplified method).
pub fn fillet_capacity(a: f64, l: f64, grade: &str, fu: Option<f64>, beta_w: Option<f64>, tmax: f64, na: &Value) -> Value {
    let g = crate::frame_design::grade_props("en", grade, tmax)
        .or_else(|| crate::frame_design::grade_props("en", "S235", tmax))
        .unwrap_or(json!({ "fy": 235.0, "fu": 360.0 }));
    let grade_fu = g.get("fu").and_then(Value::as_f64).unwrap_or(360.0);
    let grade_fy = g.get("fy").and_then(Value::as_f64).unwrap_or(235.0);
    let bw_map = crate::frame_weld::beta_w();
    let bw = beta_w.or_else(|| bw_map.get(grade).and_then(Value::as_f64)).unwrap_or(1.0);
    let mat = json!({ "fu": fu.unwrap_or(grade_fu), "fy": grade_fy, "betaW": bw });
    let seg = json!({ "kind": "fillet", "size": a * std::f64::consts::SQRT_2, "y1": 0.0, "z1": 0.0, "y2": l, "z2": 0.0 });
    let w = json!({ "code": "en", "fexx": 0.0, "betaW": beta_w, "na": { "steel": na } });
    let chks = crate::frame_weld::segment_checks(&seg, &json!({ "qx": 0.0, "qy": 1.0, "qz": 0.0 }), &w, &mat);
    let cap = chks.iter().find(|c| c["id"] == json!("fillet-weld")).and_then(|c| c["capacity"].as_f64()).unwrap_or(0.0);
    let per_mm = cap;
    json!({
        "perMm": per_mm, "FwRd": per_mm * l, "fvwd": per_mm / a, "betaW": bw, "fu": mat["fu"],
        "clause": "EN 1993-1-8 §4.5.3.3 (4.3), (4.4), JRC pp. 103-105", "page": 103
    })
}
/// `weldLengthNeeded({ F, a, fu, betaW }, na)`.
pub fn weld_length_needed(f: f64, a: f64, fu: f64, beta_w: f64, na: &Value) -> f64 {
    f * SQRT3 * beta_w * gm(na, "gammaM2") / (a * fu)
}
/// `finPlateWeld({ a, L, VEd, MEd, grade, fu, betaW }, na)`.
pub fn fin_plate_weld(a: f64, l: f64, v_ed: f64, m_ed: f64, grade: &str, fu: Option<f64>, beta_w: Option<f64>, na: &Value) -> Value {
    let g = crate::frame_design::grade_props("en", grade, 0.0)
        .or_else(|| crate::frame_design::grade_props("en", "S235", 0.0))
        .unwrap_or(json!({ "fy": 235.0, "fu": 360.0 }));
    let bw_map = crate::frame_weld::beta_w();
    let bw = beta_w.or_else(|| bw_map.get(grade).and_then(Value::as_f64)).unwrap_or(1.0);
    let f = fu.unwrap_or_else(|| g.get("fu").and_then(Value::as_f64).unwrap_or(360.0));
    let sig_w = m_ed / (2.0 * a * l * l / 6.0);
    let sig_p = sig_w / std::f64::consts::SQRT_2;
    let tau_l = v_ed / (2.0 * a * l);
    let eq = (sig_p * sig_p + 3.0 * (sig_p * sig_p + tau_l * tau_l)).sqrt();
    json!({
        "sigW": sig_w, "sigPerp": sig_p, "tauPerp": sig_p, "tauPar": tau_l, "vonMises": eq,
        "limitEq": f / (bw * gm(na, "gammaM2")), "limitPerp": 0.9 * f / gm(na, "gammaM2"), "limitPerpJrc": f / gm(na, "gammaM2"),
        "unverifiedLimitPerp": true, "clause": "EN 1993-1-8 §4.5.3.2 (4.1), JRC pp. 106-107", "page": 107
    })
}
/// `concreteClass(name)`: C12/15 … C50/60.
pub fn concrete_class(name: &str) -> Option<Value> {
    let t = name.trim();
    let rest = t.strip_prefix('C')?;
    let (a, b) = rest.split_once('/')?;
    if a.len() != 2 || b.len() != 2 {
        return None;
    }
    let fck: i64 = a.parse().ok()?;
    let cube: i64 = b.parse().ok()?;
    if ![12, 16, 20, 25, 30, 35, 40, 45, 50].contains(&fck) || cube <= fck {
        return None;
    }
    Some(json!({ "name": t, "fck": fck, "fcu": cube }))
}
/// `baseKj({ a, b, ar, br, h })`.
pub fn base_kj(a: f64, b: f64, ar: f64, br: f64, h: f64) -> Value {
    let a1 = (a + 2.0 * ar).min(3.0 * a).min(a + h);
    let b1 = (b + 2.0 * br).min(3.0 * b).min(b + h);
    json!({ "kj": (a1 * b1 / (a * b)).sqrt(), "a1": a1, "b1": b1, "clause": "EN 1993-1-8 §6.2.5, JRC p. 126", "page": 126 })
}
/// `baseFjd({ fck, kj, betaJ }, na)`.
pub fn base_fjd(fck: f64, kj: f64, beta_j: Option<f64>, na: &Value) -> Value {
    let bj = beta_j.unwrap_or_else(|| na.get("betaJ").and_then(Value::as_f64).unwrap_or(2.0 / 3.0));
    json!({ "fjd": bj * kj * fck / gm(na, "gammaC"), "clause": "EN 1993-1-8 §6.2.5 (6.6), JRC pp. 126, 129", "page": 126 })
}
/// `stripWidth({ t, fy, fjd }, na)`.
pub fn strip_width(t: f64, fy: f64, fjd: f64, na: &Value) -> f64 {
    t * (fy / (3.0 * fjd * gm(na, "gammaM0"))).sqrt()
}
/// `hShapeAeff({ a, b, hc, bc, tf, tw, c })`.
pub fn h_shape_aeff(a: f64, b: f64, hc: f64, bc: f64, tf: f64, tw: f64, c: f64) -> f64 {
    let w = b.min(bc + 2.0 * c);
    let l = a.min(hc + 2.0 * c);
    w * l - (w - tw - 2.0 * c).max(0.0) * (hc - 2.0 * tf - 2.0 * c).max(0.0)
}
/// `tStubLeff1({ m, ea, eb, p, b })`.
pub fn t_stub_leff1(m: f64, ea: f64, eb: f64, p: f64, b: f64) -> f64 {
    [
        4.0 * m + 1.25 * ea,
        2.0 * std::f64::consts::PI * m,
        b * 0.5,
        2.0 * m + 0.625 * ea + 0.5 * p,
        2.0 * m + 0.625 * ea + eb,
        2.0 * std::f64::consts::PI * m + 4.0 * eb,
        2.0 * std::f64::consts::PI * m + 2.0 * p,
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}
/// `tStubM({ ec, awf })`.
pub fn t_stub_m(ec: f64, awf: f64) -> f64 {
    ec - 0.8 * awf * std::f64::consts::SQRT_2
}
/// `tStubTension({ leff, t, fy, m, nBolts, BtRd }, na)`.
pub fn t_stub_tension(leff: f64, t: f64, fy: f64, m: f64, n_bolts: f64, bt_rd: f64, na: &Value) -> Value {
    let ft12 = 2.0 * leff * t * t * fy / (4.0 * m * gm(na, "gammaM0"));
    let ft3 = n_bolts * bt_rd;
    json!({ "FT12Rd": ft12, "FT3Rd": ft3, "FTRd": ft12.min(ft3), "clause": "EN 1993-1-8 §6.2.4, JRC p. 128", "page": 128 })
}
/// `baseMoment({ NEd, FT, rt, hc, bc, tf, fy, t, fjd }, na)`.
pub fn base_moment(n_ed: f64, ft: f64, rt: f64, hc: f64, bc: f64, tf: f64, fy: f64, t: f64, fjd: f64, na: &Value) -> Value {
    let fc = n_ed + ft;
    let c = strip_width(t, fy, fjd, na);
    let aeff = fc / fjd;
    let beff = aeff / (bc + 2.0 * c);
    let rc = hc / 2.0 + c - beff / 2.0;
    let ok = fc > 0.0 && beff <= tf + 2.0 * c;
    json!({ "MRd": ft * rt + aeff * fjd * rc, "FC": fc, "Aeff": aeff, "c": c, "beff": beff, "rc": rc, "ok": ok, "clause": "EN 1993-1-8 §6.2.8, JRC pp. 129-130", "page": 129 })
}
/// `columnMN({ Mpl, N, Npl, A, b, tf })`.
pub fn column_mn(mpl: f64, n: f64, npl: f64, a: f64, b: f64, tf: f64) -> f64 {
    mpl * (1.0 - n / npl) / (1.0 - 0.5 * (a - 2.0 * b * tf) / a)
}
/// `anchorShear({ cls, As, n, NcEd, Cfd }, na)`.
pub fn anchor_shear(cls: &Value, a_s: f64, n: f64, nc_ed: f64, cfd: f64, na: &Value) -> Value {
    let f1 = bolt_shear(cls, a_s, 1.0, None, false, na)["FvRd"].as_f64().unwrap_or(0.0);
    let fub = cls.get("fub").and_then(Value::as_f64).unwrap_or(0.0);
    let fyb = cls.get("fyb").and_then(Value::as_f64).unwrap_or(0.0);
    let alpha = 0.44 - 0.0003 * fyb;
    let f2 = alpha * fub * a_s / gm(na, "gammaM2");
    let ff = if nc_ed > 0.0 { cfd * nc_ed } else { 0.0 };
    json!({
        "FvRd": ff + n * f1.min(f2), "Ff": ff, "F1": f1, "F2": f2, "alphaBc": alpha, "unverifiedF1": true,
        "clause": "EN 1993-1-8 §6.2.2, JRC p. 125 (2.71)-(2.74)", "page": 125
    })
}
fn row(id: &str, clause: &str, page: i64, ed: f64, rd: f64, unit: &str, extra: Option<Value>) -> Value {
    let ratio = if rd > 0.0 {
        ed / rd
    } else if ed > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    let mut o = json!({ "id": id, "clause": clause, "page": page, "Ed": ed, "Rd": rd, "ratio": ratio, "unit": unit });
    if let Some(Value::Object(e)) = extra
        && let Some(dst) = o.as_object_mut()
    {
        for (k, v) in e {
            dst.insert(k, v);
        }
    }
    o
}
fn steel_of(grade: &str, tmax: f64) -> Value {
    crate::frame_design::grade_props("en", grade, tmax).unwrap_or(json!({ "fy": 235.0, "fu": 360.0 }))
}
fn opt(o: &Value, k: &str) -> Option<f64> {
    o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite())
}
fn sheartab(d: &Value, fv: &Value, na: &Value, cls: &Value, out: &mut Value) {
    let pl = d.get("plate").cloned().unwrap_or(Value::Null);
    let wb = d.get("web").cloned().unwrap_or(Value::Null);
    let n = opt(d, "n").unwrap_or(1.0);
    let big_d = opt(d, "d").unwrap_or(0.0);
    let a_s = opt(d, "As").or_else(|| bolt_stress_area(big_d)).unwrap_or(0.0);
    let pfy = opt(&pl, "grade").map(|_| "").unwrap_or("");
    let pl_grade = pl.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let wb_grade = wb.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let _ = pfy;
    let pf = steel_of(pl_grade, opt(&pl, "t").unwrap_or(0.0));
    let wf = steel_of(wb_grade, opt(&wb, "t").unwrap_or(0.0));
    let v = val(fv, "VEd");
    let m = if val(fv, "MEd") != 0.0 { val(fv, "MEd") } else { v * opt(&pl, "e").unwrap_or(0.0) };
    let fvrd = bolt_shear(cls, a_s, 1.0, None, false, na)["FvRd"].as_f64().unwrap_or(0.0);
    let bp = bolt_bearing(
        &json!({
            "d": big_d, "d0": val(d, "d0"), "t": opt(&pl, "t").unwrap_or(0.0), "fu": pf["fu"], "fub": cls["fub"],
            "e1": opt(&pl, "e1"), "p1": if n > 1.0 { opt(d, "p1") } else { None }, "e2": opt(&pl, "e2"), "conservative": true
        }),
        na,
    );
    let bw = bolt_bearing(
        &json!({
            "d": big_d, "d0": val(d, "d0"), "t": opt(&wb, "t").unwrap_or(0.0), "fu": wf["fu"], "fub": cls["fub"],
            "e1": opt(&wb, "e1"), "p1": if n > 1.0 { opt(d, "p1") } else { None }, "e2": opt(&wb, "e2"), "conservative": true
        }),
        na,
    );
    let minv = fvrd.min(bp["FbRd"].as_f64().unwrap_or(0.0)).min(bw["FbRd"].as_f64().unwrap_or(0.0));
    out["VRd"] = json!(n * (minv / 100.0).floor() * 100.0);
    let push = |o: &mut Value, r: Value| {
        if let Some(a) = o.get_mut("rows").and_then(Value::as_array_mut) {
            a.push(r);
        }
    };
    push(out, row("boltShear", "EN 1993-1-8 Table 3.4", 90, v / 1000.0, n * fvrd / 1000.0, "kN", None));
    push(out, row("bearingPlate", "EN 1993-1-8 Table 3.4", 90, v / 1000.0, n * bp["FbRd"].as_f64().unwrap_or(0.0) / 1000.0, "kN", None));
    push(out, row("bearingWeb", "EN 1993-1-8 Table 3.4", 90, v / 1000.0, n * bw["FbRd"].as_f64().unwrap_or(0.0) / 1000.0, "kN", None));
    let bt = |t: f64, g: &Value, e1: f64, e2: f64| -> f64 {
        let d0 = val(d, "d0");
        let p1 = opt(d, "p1").unwrap_or(0.0);
        block_tearing(
            t * (e2 - d0 / 2.0),
            t * (e1 + (n - 1.0) * p1 - (n - 0.5) * d0),
            g["fu"].as_f64().unwrap_or(0.0),
            g["fy"].as_f64().unwrap_or(0.0),
            na,
        )["Veff2Rd"]
            .as_f64()
            .unwrap_or(0.0)
    };
    push(
        out,
        row(
            "blockPlate",
            "EN 1993-1-8 §3.10.2",
            107,
            v / 1000.0,
            bt(opt(&pl, "t").unwrap_or(0.0), &pf, opt(&pl, "e1").unwrap_or(0.0), opt(&pl, "e2").unwrap_or(0.0)) / 1000.0,
            "kN",
            None,
        ),
    );
    push(
        out,
        row(
            "blockWeb",
            "EN 1993-1-8 §3.10.2",
            108,
            v / 1000.0,
            bt(opt(&wb, "t").unwrap_or(0.0), &wf, opt(&wb, "e1").unwrap_or(0.0), opt(&wb, "e2").unwrap_or(0.0)) / 1000.0,
            "kN",
            None,
        ),
    );
    push(
        out,
        row(
            "shearPlate",
            "EN 1993-1-1 (6.18)",
            108,
            v / 1000.0,
            plate_shear(opt(&pl, "t").unwrap_or(0.0) * opt(&pl, "h").unwrap_or(0.0), pf["fy"].as_f64().unwrap_or(0.0), na)["VplRd"]
                .as_f64()
                .unwrap_or(0.0)
                / 1000.0,
            "kN",
            None,
        ),
    );
    push(
        out,
        row(
            "bendingPlate",
            "EN 1993-1-1 (6.13)",
            108,
            m / 1e6,
            plate_bending(opt(&pl, "t").unwrap_or(0.0), opt(&pl, "h").unwrap_or(0.0), pf["fy"].as_f64().unwrap_or(0.0), na)["MelRd"]
                .as_f64()
                .unwrap_or(0.0)
                / 1e6,
            "kNm",
            None,
        ),
    );
    if opt(&pl, "a").unwrap_or(0.0) > 0.0 {
        let bwv = opt(d, "betaW");
        let w = fin_plate_weld(opt(&pl, "a").unwrap_or(0.0), opt(&pl, "h").unwrap_or(0.0), v, m, pl_grade, None, bwv, na);
        push(
            out,
            row(
                "weldCombined",
                "EN 1993-1-8 §4.5.3.2",
                107,
                w["vonMises"].as_f64().unwrap_or(0.0),
                w["limitEq"].as_f64().unwrap_or(0.0),
                "MPa",
                None,
            ),
        );
        push(
            out,
            row(
                "weldNormal",
                "EN 1993-1-8 §4.5.3.2",
                107,
                w["sigPerp"].as_f64().unwrap_or(0.0),
                w["limitPerp"].as_f64().unwrap_or(0.0),
                "MPa",
                Some(json!({ "unverified": true })),
            ),
        );
        out["weld"] = w;
    }
    out["bolt"] = json!({ "Fv": fvrd, "FbPlate": bp["FbRd"], "FbWeb": bw["FbRd"], "kPlate": bp["k1"], "aPlate": bp["alphaB"], "kWeb": bw["k1"], "aWeb": bw["alphaB"] });
    if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
        a.push(json!("eccentricityIgnored"));
        a.push(json!("axialIgnored"));
    }
}
fn header_plate(d: &Value, fv: &Value, na: &Value, cls: &Value, out: &mut Value) {
    let pl = d.get("plate").cloned().unwrap_or(Value::Null);
    let bw = d.get("beamWeb").cloned().unwrap_or(Value::Null);
    let su = d.get("support").cloned().unwrap_or(Value::Null);
    let n = opt(d, "n").unwrap_or(1.0);
    let big_d = opt(d, "d").unwrap_or(0.0);
    let a_s = opt(d, "As").or_else(|| bolt_stress_area(big_d)).unwrap_or(0.0);
    let pl_grade = pl.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let bw_grade = bw.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let su_grade = su.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let pf = steel_of(pl_grade, opt(&pl, "t").unwrap_or(0.0));
    let bf = steel_of(bw_grade, opt(&bw, "t").unwrap_or(0.0));
    let sf = steel_of(su_grade, opt(&su, "t").unwrap_or(0.0));
    let v = val(fv, "VEd");
    let fvrd = bolt_shear(cls, a_s, 1.0, None, false, na)["FvRd"].as_f64().unwrap_or(0.0);
    let bearing = |t: f64, f: &Value| -> Value {
        bolt_bearing(
            &json!({
                "d": big_d, "d0": val(d, "d0"), "t": t, "fu": f["fu"], "fub": cls["fub"],
                "e1": opt(&pl, "e1"), "p1": opt(d, "p1"), "e2": opt(&pl, "e2"), "p2": opt(d, "p2"), "conservative": true
            }),
            na,
        )
    };
    let bs = bearing(opt(&su, "t").unwrap_or(0.0), &sf);
    let bpl = bearing(opt(&pl, "t").unwrap_or(0.0), &pf);
    let push = |o: &mut Value, r: Value| {
        if let Some(a) = o.get_mut("rows").and_then(Value::as_array_mut) {
            a.push(r);
        }
    };
    push(
        out,
        row(
            "shearWeb",
            "EN 1993-1-1 (6.18)",
            104,
            v / 1000.0,
            plate_shear(
                opt(&bw, "t").unwrap_or(0.0) * opt(&bw, "hShear").or_else(|| opt(&pl, "h")).unwrap_or(0.0),
                bf["fy"].as_f64().unwrap_or(0.0),
                na,
            )["VplRd"]
                .as_f64()
                .unwrap_or(0.0)
                / 1000.0,
            "kN",
            None,
        ),
    );
    push(out, row("boltShear", "EN 1993-1-8 Table 3.4", 104, v / 1000.0, n * fvrd / 1000.0, "kN", None));
    push(out, row("bearingSupport", "EN 1993-1-8 Table 3.4", 105, v / 1000.0, n * bs["FbRd"].as_f64().unwrap_or(0.0) / 1000.0, "kN", None));
    push(out, row("bearingPlate", "EN 1993-1-8 Table 3.4", 105, v / 1000.0, n * bpl["FbRd"].as_f64().unwrap_or(0.0) / 1000.0, "kN", None));
    if let Some(wld) = d.get("weld")
        && opt(wld, "a").unwrap_or(0.0) > 0.0
    {
        let grade = if pf["fu"].as_f64().unwrap_or(0.0) <= bf["fu"].as_f64().unwrap_or(0.0) { pl_grade } else { bw_grade };
        let cap = fillet_capacity(
            opt(wld, "a").unwrap_or(0.0),
            opt(wld, "L").unwrap_or(0.0) * opt(wld, "n").unwrap_or(2.0),
            grade,
            None,
            None,
            0.0,
            na,
        );
        push(out, row("weldShear", "EN 1993-1-8 §4.5.3.3", 105, v / 1000.0, cap["FwRd"].as_f64().unwrap_or(0.0) / 1000.0, "kN", None));
    }
    out["bolt"] = json!({ "Fv": fvrd, "FbSupport": bs["FbRd"], "FbPlate": bpl["FbRd"] });
    if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
        a.push(json!("endplateShearOnly"));
    }
}
fn baseplate(d: &Value, fv: &Value, na: &Value, cls: &Value, out: &mut Value) {
    let col = d.get("column").cloned().unwrap_or(Value::Null);
    let pl = d.get("plate").cloned().unwrap_or(Value::Null);
    let cc_name = d.pointer("/concrete/class").and_then(Value::as_str).unwrap_or("");
    let an = d.get("anchor").cloned().unwrap_or(Value::Null);
    let Some(cc) = concrete_class(cc_name) else {
        if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!("needsConcrete"));
        }
        return;
    };
    let pl_grade = pl.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let col_grade = col.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let pf = steel_of(pl_grade, opt(&pl, "t").unwrap_or(0.0));
    let cf = steel_of(col_grade, 0.0);
    let kj = base_kj(
        opt(&pl, "a").unwrap_or(0.0),
        opt(&pl, "b").unwrap_or(0.0),
        opt(d.pointer("/concrete/ar").unwrap_or(&Value::Null), "").unwrap_or(0.0),
        d.pointer("/concrete/br").and_then(Value::as_f64).unwrap_or(0.0),
        d.pointer("/concrete/h").and_then(Value::as_f64).unwrap_or(0.0),
    );
    let fjd =
        base_fjd(cc["fck"].as_f64().unwrap_or(0.0), kj["kj"].as_f64().unwrap_or(0.0), opt(d, "betaJ"), na)["fjd"].as_f64().unwrap_or(0.0);
    let c = strip_width(opt(&pl, "t").unwrap_or(0.0), pf["fy"].as_f64().unwrap_or(0.0), fjd, na);
    let aeff = h_shape_aeff(
        opt(&pl, "a").unwrap_or(0.0),
        opt(&pl, "b").unwrap_or(0.0),
        opt(&col, "hc").unwrap_or(0.0),
        opt(&col, "bc").unwrap_or(0.0),
        opt(&col, "tf").unwrap_or(0.0),
        opt(&col, "tw").unwrap_or(0.0),
        c,
    );
    let nrd = aeff * fjd;
    let npl = opt(&col, "A").unwrap_or(0.0) * cf["fy"].as_f64().unwrap_or(0.0) / gm(na, "gammaM0");
    let n = val(fv, "NEd");
    let m = val(fv, "MEd");
    let v = val(fv, "VEd");
    out["base"] = json!({ "kj": kj["kj"], "fjd": fjd, "c": c, "Aeff": aeff, "NRd": nrd, "Npl": npl });
    let a_s = opt(&an, "As").or_else(|| bolt_stress_area(opt(&an, "d").unwrap_or(0.0))).unwrap_or(0.0);
    let fuk = opt(&an, "fuk").or_else(|| cls.get("fub").and_then(Value::as_f64)).unwrap_or(0.0);
    let bt_rd = 0.9 * fuk * a_s / gm(na, "gammaM2");
    let nanch = opt(&an, "n").unwrap_or(4.0);
    let ntension = (nanch / 2.0).floor().max(1.0);
    let push = |o: &mut Value, r: Value| {
        if let Some(a) = o.get_mut("rows").and_then(Value::as_array_mut) {
            a.push(r);
        }
    };
    if n < 0.0 {
        push(out, row("anchorTension", "EN 1993-1-8 Table 3.4", 90, -n / 1000.0, nanch * bt_rd / 1000.0, "kN", None));
    } else if m <= 0.0 {
        push(out, row("concreteBearing", "EN 1993-1-8 §6.2.5", 127, n / 1000.0, nrd / 1000.0, "kN", None));
    }
    if m > 0.0 && n >= 0.0 {
        let mmv = t_stub_m(opt(&an, "ec").unwrap_or(0.0), opt(d, "weldThroat").unwrap_or(0.0));
        let leff = t_stub_leff1(
            mmv,
            opt(&an, "ea").unwrap_or(0.0),
            opt(&an, "eb").unwrap_or(0.0),
            opt(&an, "p").unwrap_or(0.0),
            opt(&pl, "b").unwrap_or(0.0),
        );
        let tst = t_stub_tension(leff, opt(&pl, "t").unwrap_or(0.0), pf["fy"].as_f64().unwrap_or(0.0), mmv, ntension, bt_rd, na);
        let bm = base_moment(
            n,
            tst["FTRd"].as_f64().unwrap_or(0.0),
            opt(&col, "hc").unwrap_or(0.0) / 2.0 + opt(&an, "ec").unwrap_or(0.0),
            opt(&col, "hc").unwrap_or(0.0),
            opt(&col, "bc").unwrap_or(0.0),
            opt(&col, "tf").unwrap_or(0.0),
            pf["fy"].as_f64().unwrap_or(0.0),
            opt(&pl, "t").unwrap_or(0.0),
            fjd,
            na,
        );
        out["base"]["m"] = json!(mmv);
        out["base"]["leff"] = json!(leff);
        out["base"]["FT12"] = tst["FT12Rd"].clone();
        out["base"]["FT3"] = tst["FT3Rd"].clone();
        out["base"]["MRd"] = bm["MRd"].clone();
        out["base"]["beff"] = bm["beff"].clone();
        out["base"]["rc"] = bm["rc"].clone();
        out["base"]["momentValid"] = bm["ok"].clone();
        if bm["ok"].as_bool() == Some(true) {
            push(out, row("baseMoment", "EN 1993-1-8 §6.2.8", 129, m / 1e6, bm["MRd"].as_f64().unwrap_or(0.0) / 1e6, "kNm", None));
        } else if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!("baseMomentInvalid"));
        }
        out["base"]["Mpl"] = json!(opt(&col, "Wpl").unwrap_or(0.0) * cf["fy"].as_f64().unwrap_or(0.0) / gm(na, "gammaM0"));
    }
    if v > 0.0 && opt(&an, "d").unwrap_or(0.0) > 0.0 {
        let cls_use = if opt(&an, "fuk").unwrap_or(0.0) > 0.0 {
            json!({ "fub": opt(&an, "fuk"), "fyb": opt(&an, "fyk").unwrap_or(0.6 * opt(&an, "fuk").unwrap_or(0.0)), "alphaV": 0.6 })
        } else {
            cls.clone()
        };
        let s = anchor_shear(&cls_use, a_s, nanch, n.max(0.0), 0.2, na);
        push(
            out,
            row(
                "anchorShear",
                "EN 1993-1-8 §6.2.2",
                125,
                v / 1000.0,
                s["FvRd"].as_f64().unwrap_or(0.0) / 1000.0,
                "kN",
                Some(json!({ "unverified": true })),
            ),
        );
    }
    if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
        a.push(json!("baseStiffnessNotBuilt"));
    }
}
fn gusset(d: &Value, fv: &Value, na: &Value, cls: &Value, out: &mut Value) {
    let br = d.get("brace").cloned().unwrap_or(Value::Null);
    let gu = d.get("gusset").cloned().unwrap_or(Value::Null);
    let n = opt(d, "n").unwrap_or(0.0);
    let push = |o: &mut Value, r: Value| {
        if let Some(a) = o.get_mut("rows").and_then(Value::as_array_mut) {
            a.push(r);
        }
    };
    if opt(&br, "A").is_none_or(|v| v <= 0.0) {
        if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!("notChecked.gussetTube"));
        }
        return;
    }
    let br_grade = br.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let gu_grade = gu.get("grade").and_then(Value::as_str).unwrap_or("S355");
    let bf = steel_of(br_grade, opt(&br, "t").unwrap_or(0.0));
    let _gf = steel_of(gu_grade, opt(&gu, "t").unwrap_or(0.0));
    let nn = val(fv, "NEd").abs();
    let support_weld = |out: &mut Value| {
        if let Some(wld) = d.get("weld")
            && opt(wld, "a").unwrap_or(0.0) > 0.0
            && opt(wld, "L").unwrap_or(0.0) > 0.0
        {
            let w = fillet_capacity(opt(wld, "a").unwrap_or(0.0), opt(wld, "L").unwrap_or(0.0), gu_grade, None, None, 0.0, na);
            push(
                out,
                row(
                    "weldSimple",
                    "EN 1993-1-8 §4.5.3.3",
                    103,
                    nn / 1000.0,
                    w["FwRd"].as_f64().unwrap_or(0.0) / 1000.0,
                    "kN",
                    Some(json!({ "simplified": true })),
                ),
            );
        }
    };
    if br.get("tube").and_then(Value::as_bool) == Some(true) {
        push(
            out,
            row(
                "grossSection",
                "EN 1993-1-1 (6.6)",
                95,
                nn / 1000.0,
                opt(&br, "A").unwrap_or(0.0) * bf["fy"].as_f64().unwrap_or(0.0) / gm(na, "gammaM0") / 1000.0,
                "kN",
                None,
            ),
        );
        if val(fv, "NEd") > 0.0 {
            let anet = opt(&br, "A").unwrap_or(0.0) - 2.0 * opt(&gu, "t").unwrap_or(0.0) * opt(&br, "t").unwrap_or(0.0);
            push(
                out,
                row(
                    "netSection",
                    "EN 1993-1-1 (6.7)",
                    95,
                    nn / 1000.0,
                    net_section(anet, bf["fu"].as_f64().unwrap_or(0.0), na)["NuRd"].as_f64().unwrap_or(0.0) / 1000.0,
                    "kN",
                    Some(json!({ "simplified": true })),
                ),
            );
        }
        if let Some(kn) = d.get("knife")
            && opt(kn, "a").unwrap_or(0.0) > 0.0
            && opt(kn, "L").unwrap_or(0.0) > 0.0
        {
            let grade = if bf["fu"].as_f64().unwrap_or(0.0) <= _gf["fu"].as_f64().unwrap_or(0.0) { br_grade } else { gu_grade };
            let w = fillet_capacity(opt(kn, "a").unwrap_or(0.0), opt(kn, "L").unwrap_or(0.0), grade, None, None, 0.0, na);
            push(
                out,
                row(
                    "weldKnife",
                    "EN 1993-1-8 §4.5.3.3",
                    103,
                    nn / 1000.0,
                    w["FwRd"].as_f64().unwrap_or(0.0) / 1000.0,
                    "kN",
                    Some(json!({ "simplified": true })),
                ),
            );
        }
        support_weld(out);
        if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!("gussetTubeSlot"));
            a.push(json!("gussetPlateNotChecked"));
            a.push(json!("gussetBucklingNotChecked"));
        }
        return;
    }
    if n < 1.0 {
        if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!("notChecked.gussetTube"));
        }
        return;
    }
    let big_d = opt(d, "d").unwrap_or(0.0);
    let a_s = opt(d, "As").or_else(|| bolt_stress_area(big_d)).unwrap_or(0.0);
    let fvrd = bolt_shear(cls, a_s, 1.0, None, false, na)["FvRd"].as_f64().unwrap_or(0.0);
    let bearing = |t: f64, f: &Value, e1: f64| -> (f64, f64) {
        let end = bolt_bearing(
            &json!({ "d": big_d, "d0": val(d, "d0"), "t": t, "fu": f["fu"], "fub": cls["fub"], "e1": e1, "p1": if n > 1.0 { opt(d, "p1") } else { None }, "e2": opt(d, "e2"), "conservative": false, "position": "end" }),
            na,
        );
        let inner = bolt_bearing(
            &json!({ "d": big_d, "d0": val(d, "d0"), "t": t, "fu": f["fu"], "fub": cls["fub"], "e1": e1, "p1": opt(d, "p1"), "e2": opt(d, "e2"), "conservative": false, "position": "inner" }),
            na,
        );
        (end["FbRd"].as_f64().unwrap_or(0.0), inner["FbRd"].as_f64().unwrap_or(0.0))
    };
    let e1 = opt(d, "e1").unwrap_or(0.0);
    let (be, bi) = bearing(opt(&br, "t").unwrap_or(0.0), &bf, e1);
    let (bge, bgi) = bearing(opt(&gu, "t").unwrap_or(0.0), &steel_of(gu_grade, opt(&gu, "t").unwrap_or(0.0)), opt(&gu, "e1").unwrap_or(e1));
    let sum = |e: f64, i: f64| e + (n - 1.0) * i;
    push(out, row("boltShear", "EN 1993-1-8 Table 3.4", 96, nn / 1000.0, n * fvrd / 1000.0, "kN", None));
    push(out, row("bearingBrace", "EN 1993-1-8 Table 3.4", 97, nn / 1000.0, sum(be, bi) / 1000.0, "kN", None));
    push(out, row("bearingGusset", "EN 1993-1-8 Table 3.4", 97, nn / 1000.0, sum(bge, bgi) / 1000.0, "kN", None));
    push(
        out,
        row(
            "grossSection",
            "EN 1993-1-1 (6.6)",
            95,
            nn / 1000.0,
            opt(&br, "A").unwrap_or(0.0) * bf["fy"].as_f64().unwrap_or(0.0) / gm(na, "gammaM0") / 1000.0,
            "kN",
            None,
        ),
    );
    if val(fv, "NEd") > 0.0 {
        push(
            out,
            row(
                "netSection",
                "EN 1993-1-1 (6.7)",
                95,
                nn / 1000.0,
                net_section(
                    opt(&br, "A").unwrap_or(0.0) - val(d, "d0") * opt(&br, "t").unwrap_or(0.0),
                    bf["fu"].as_f64().unwrap_or(0.0),
                    na,
                )["NuRd"]
                    .as_f64()
                    .unwrap_or(0.0)
                    / 1000.0,
                "kN",
                None,
            ),
        );
    }
    support_weld(out);
    if let Some(a) = out.get_mut("notes").and_then(Value::as_array_mut) {
        a.push(json!("gussetAngleEccentricity"));
        a.push(json!("gussetPlateNotChecked"));
        a.push(json!("gussetBucklingNotChecked"));
    }
}
/// `checkConnection(desc, forces, na)`: the EN joint checks for sheartab/endplate/baseplate/gusset.
pub fn check_connection(desc: &Value, forces: &Value, na_in: Option<&Value>) -> Value {
    let na = clean_joint_na(na_in);
    let f = json!({
        "VEd": val(forces, "VEd").abs(), "NEd": val(forces, "NEd"), "MEd": val(forces, "MEd").abs(), "VhEd": val(forces, "VhEd").abs()
    });
    let mut out = json!({
        "ok": true, "checked": false, "rows": [], "governing": Value::Null, "notes": [], "edition": EDITION, "source": SOURCE
    });
    let finish = |mut out: Value| -> Value {
        let rows: Vec<Value> = out
            .get("rows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r.get("ratio").and_then(Value::as_f64).is_some_and(f64::is_finite))
            .collect();
        let governing = rows
            .iter()
            .max_by(|a, b| a["ratio"].as_f64().unwrap_or(0.0).total_cmp(&b["ratio"].as_f64().unwrap_or(0.0)))
            .cloned()
            .unwrap_or(Value::Null);
        let ok = rows.iter().all(|r| r["ratio"].as_f64().unwrap_or(0.0) <= 1.0 + 1e-9);
        let checked = !rows.is_empty();
        out["rows"] = json!(rows);
        out["governing"] = governing;
        out["ok"] = json!(ok);
        out["checked"] = json!(checked);
        out
    };
    let cls = bolt_class(desc.get("boltClass").and_then(Value::as_str).unwrap_or(""));
    let grades: Vec<&str> = ["plate", "web", "beamWeb", "support", "brace", "gusset", "column"]
        .iter()
        .filter_map(|k| desc.pointer(&format!("/{k}/grade")).and_then(Value::as_str))
        .collect();
    let ty = desc.get("type").and_then(Value::as_str).unwrap_or("");
    let note = |o: &mut Value, s: &str| {
        if let Some(a) = o.get_mut("notes").and_then(Value::as_array_mut) {
            a.push(json!(s));
        }
    };
    if ty == "splice" || ty == "mitre" {
        note(&mut out, &format!("notChecked.{ty}"));
        return finish(out);
    }
    if ty == "endplate" && val(&f, "MEd") > 0.0 {
        note(&mut out, "notChecked.endplateMoment");
        return finish(out);
    }
    if !["sheartab", "endplate", "baseplate", "gusset"].contains(&ty) {
        note(&mut out, "notChecked.type");
        return finish(out);
    }
    if ty != "baseplate" && cls.is_none() {
        note(&mut out, "needsEN");
        out["needsEN"] = json!(true);
        return finish(out);
    }
    if ty == "baseplate" && cls.is_none() && !desc.pointer("/anchor/fuk").and_then(Value::as_f64).is_some_and(|v| v > 0.0) {
        note(&mut out, "needsEN");
        out["needsEN"] = json!(true);
        return finish(out);
    }
    if grades.iter().any(|g| crate::frame_design::grade_props("en", g, 0.0).is_none()) {
        note(&mut out, "needsEN");
        out["needsEN"] = json!(true);
        return finish(out);
    }
    for s in ["notBuilt.bolts", "notBuilt.support", "notBuilt.members"] {
        note(&mut out, s);
    }
    let cls_v = cls.unwrap_or(json!({ "fub": 0.0, "fyb": 0.0, "alphaV": 0.0 }));
    match ty {
        "sheartab" => sheartab(desc, &f, &na, &cls_v, &mut out),
        "endplate" => header_plate(desc, &f, &na, &cls_v, &mut out),
        "baseplate" => baseplate(desc, &f, &na, &cls_v, &mut out),
        _ => gusset(desc, &f, &na, &cls_v, &mut out),
    }
    finish(out)
}

pub fn _keep(_: Option<&Value>) -> Value {
    let mut m = Map::new();
    m.insert("bolt_table".into(), bolt_table());
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn en_joint_resistances() {
        let na = clean_joint_na(None);
        assert_eq!(na["gammaC"].as_f64(), Some(1.5));
        assert_eq!(na["betaJ"].as_f64(), Some(2.0 / 3.0));
        let cls = bolt_class("8.8").expect("class");
        assert_eq!(cls["fyb"].as_f64(), Some(640.0));
        assert_eq!(cls["fub"].as_f64(), Some(800.0));
        assert_eq!(cls["alphaV"].as_f64(), Some(0.6));
        assert!(bolt_class("9.9").is_none());
        assert_eq!(bolt_stress_area(20.0), Some(245.0));
        assert_eq!(bolt_stress_area(22.0), Some(303.0));
        assert_eq!(bolt_shear(&cls, 245.0, 1.0, None, false, &na)["FvRd"].as_f64(), Some(94080.0));
        let bear = bolt_bearing(
            &json!({ "d": 20.0, "d0": 22.0, "t": 10.0, "fu": 490.0, "fub": 800.0, "e1": 40.0, "p1": 60.0, "e2": 40.0, "conservative": true }),
            &na,
        );
        assert!((bear["FbRd"].as_f64().unwrap_or(0.0) - 118775.99999999997).abs() < 1e-6);
        assert_eq!(bear["k1"].as_f64(), Some(2.5));
        assert!((bear["alphaB"].as_f64().unwrap_or(0.0) - 0.606).abs() < 1e-12);
        assert_eq!(bolt_tension(&cls, 245.0, 0.9, &na)["FtRd"].as_f64(), Some(141120.0));
        assert!((bolt_punching(30.0, 10.0, 490.0, &na)["BpRd"].as_f64().unwrap_or(0.0) - 221670.7776372958).abs() < 1e-6);
        assert!((bolt_combined(50.0, 100.0, 20.0, 100.0)["ratio"].as_f64().unwrap_or(0.0) - 0.6428571428571428).abs() < 1e-12);
        assert_eq!(net_section(1000.0, 490.0, &na)["NuRd"].as_f64(), Some(352800.0));
        assert!((block_tearing(300.0, 800.0, 490.0, 355.0, &na)["Veff2Rd"].as_f64().unwrap_or(0.0) - 222767.47644985374).abs() < 1e-6);
        assert_eq!(block_tearing(300.0, 800.0, 490.0, 355.0, &na)["unverifiedVeff1"], json!(true));
        assert!((plate_shear(1000.0, 355.0, &na)["VplRd"].as_f64().unwrap_or(0.0) - 204959.34556231715).abs() < 1e-6);
        assert!((plate_bending(10.0, 200.0, 355.0, &na)["MelRd"].as_f64().unwrap_or(0.0) - 23666666.666666668).abs() < 1e-6);
        let fil = fillet_capacity(5.0, 200.0, "S355", None, None, 0.0, &na);
        assert!((fil["perMm"].as_f64().unwrap_or(0.0) - 1257.340586235185).abs() < 1e-6);
        assert!((fil["FwRd"].as_f64().unwrap_or(0.0) - 251468.11724703698).abs() < 1e-6);
        assert_eq!(fil["betaW"].as_f64(), Some(0.9));
        assert!((weld_length_needed(100000.0, 5.0, 490.0, 0.9, &na) - 79.53294524550967).abs() < 1e-9);
        let fin = fin_plate_weld(5.0, 200.0, 100000.0, 10000000.0, "S355", None, None, &na);
        assert!((fin["sigW"].as_f64().unwrap_or(0.0) - 150.0).abs() < 1e-9);
        assert!((fin["vonMises"].as_f64().unwrap_or(0.0) - 229.128784747792).abs() < 1e-9);
        assert!((fin["limitEq"].as_f64().unwrap_or(0.0) - 435.55555555555554).abs() < 1e-9);
        assert_eq!(concrete_class("C30/37"), Some(json!({ "name": "C30/37", "fck": 30, "fcu": 37 })));
        assert!(concrete_class("C30/30").is_none());
        let kj = base_kj(300.0, 400.0, 100.0, 100.0, 500.0);
        assert!((kj["kj"].as_f64().unwrap_or(0.0) - 1.5811388300841898).abs() < 1e-12);
        assert_eq!(kj["a1"].as_f64(), Some(500.0));
        let fjd = base_fjd(30.0, 1.2, None, &na);
        assert!((fjd["fjd"].as_f64().unwrap_or(0.0) - 16.0).abs() < 1e-9);
        assert!((strip_width(20.0, 355.0, 20.0, &na) - 48.64839839775475).abs() < 1e-9);
        assert!((h_shape_aeff(400.0, 300.0, 300.0, 250.0, 16.0, 10.0, 40.0) - 74520.0).abs() < 1e-9);
        assert!((t_stub_leff1(50.0, 40.0, 40.0, 80.0, 300.0) - 150.0).abs() < 1e-9);
        assert!((t_stub_m(60.0, 6.0) - 53.21177490060914).abs() < 1e-9);
        let ts = t_stub_tension(100.0, 20.0, 355.0, 50.0, 4.0, 100000.0, &na);
        assert!((ts["FT12Rd"].as_f64().unwrap_or(0.0) - 142000.0).abs() < 1e-9);
        assert_eq!(ts["FTRd"].as_f64(), Some(142000.0));
        let bm = base_moment(500000.0, 200000.0, 250.0, 300.0, 250.0, 16.0, 355.0, 20.0, 15.0, &na);
        assert!((bm["MRd"].as_f64().unwrap_or(0.0) - 149245742.57873404).abs() < 1e-6);
        assert_eq!(bm["ok"], json!(false));
        assert_eq!(column_mn(100000000.0, 200000.0, 2000000.0, 10000.0, 250.0, 16.0), 100000000.0);
        let an = anchor_shear(&cls, 245.0, 2.0, 200000.0, 0.2, &na);
        assert!((an["FvRd"].as_f64().unwrap_or(0.0) - 117772.80000000002).abs() < 1e-6);
        assert!((an["alphaBc"].as_f64().unwrap_or(0.0) - 0.248).abs() < 1e-12);
        let desc = json!({
            "type": "sheartab", "boltClass": "8.8", "d": 20.0, "d0": 22.0, "n": 2.0, "p1": 60.0,
            "plate": { "t": 10.0, "h": 300.0, "e": 50.0, "e1": 40.0, "e2": 40.0, "grade": "S355", "a": 5.0 },
            "web": { "t": 8.0, "e1": 40.0, "e2": 40.0, "grade": "S355" }
        });
        let res = check_connection(&desc, &json!({ "VEd": 100000.0, "MEd": 0.0 }), None);
        assert_eq!(res["ok"], json!(true));
        assert_eq!(res["checked"], json!(true));
        assert_eq!(res["rows"].as_array().map_or(0, Vec::len), 9);
        assert_eq!(res["rows"][0]["id"], json!("boltShear"));
        assert!((res["rows"][0]["ratio"].as_f64().unwrap_or(0.0) - 0.5314625850340137).abs() < 1e-12);
        assert_eq!(res["rows"][1]["id"], json!("bearingPlate"));
        assert!((res["rows"][1]["Rd"].as_f64().unwrap_or(0.0) - 237.55199999999994).abs() < 1e-9);
        assert_eq!(res["rows"][2]["id"], json!("bearingWeb"));
        assert_eq!(res["governing"]["id"], json!("blockWeb"));
        assert!((res["governing"]["ratio"].as_f64().unwrap_or(0.0) - 0.6437897721328866).abs() < 1e-12);
        assert_eq!(res["VRd"].as_f64(), Some(188000.0));
        assert_eq!(res["bolt"]["Fv"].as_f64(), Some(94080.0));
        assert_eq!(res["notes"].as_array().map_or(0, Vec::len), 5);
        assert_eq!(res["notes"][0], json!("notBuilt.bolts"));
        assert_eq!(res["notes"][3], json!("eccentricityIgnored"));
        assert_eq!(res["edition"], json!("EN 1993-1-8:2005+AC:2009 as reprinted in JRC EUR 27346 EN (2015), chapter 2"));
        assert_eq!(res["weld"]["unverifiedLimitPerp"], json!(true));
    }
}
