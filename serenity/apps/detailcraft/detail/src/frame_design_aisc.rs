//! frame-design-aisc.js — steel member checks to ANSI/AISC 360-16 (LRFD), doubly symmetric rolled I-shapes (0.7 SU.878).
//! Units: mm, N, MPa, N·mm. Every function names the clause; slender/welded/torsion/shape limits are refused (said).

use crate::js::max;
use serde_json::{Value, json};

pub const EDITION: &str = "ANSI/AISC 360-16";
fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
/// `props(shape, sec)` → section properties used by the AISC checks.
pub fn props(shape: &Value, sec: &Value) -> Value {
    let (d, bf, tw, tf) = (f(shape, "d"), f(shape, "bf"), f(shape, "tw"), f(shape, "tf"));
    let r = shape.get("r").and_then(Value::as_f64).unwrap_or(0.0);
    let ho = d - tf;
    let hw = d - 2.0 * (tf + r);
    let hc = d - 2.0 * tf;
    let fill = 1.0 - std::f64::consts::PI / 4.0;
    let fc = 0.2234;
    let af = fill * r * r;
    let zx = bf * tf * (d - tf) + tw * hc * hc / 4.0 + 4.0 * af * (hc / 2.0 - fc * r);
    let zy = tf * bf * bf / 2.0 + hc * tw * tw / 4.0 + 4.0 * af * (tw / 2.0 + fc * r);
    let ix = f(sec, "Iy");
    let iy = f(sec, "Iz");
    let a = f(sec, "A");
    let j = f(sec, "J");
    let sx = ix / (d / 2.0);
    let sy = iy / (bf / 2.0);
    let cw = iy * ho * ho / 4.0;
    let rx = (ix / a).sqrt();
    let ry = (iy / a).sqrt();
    let rts = ((iy * cw).sqrt() / sx).sqrt();
    json!({
        "d": d, "bf": bf, "tw": tw, "tf": tf, "r": r, "ho": ho, "hw": hw, "A": a, "Ix": ix, "Iy": iy, "J": j,
        "Zx": zx, "Zy": zy, "Sx": sx, "Sy": sy, "Cw": cw, "rx": rx, "ry": ry, "rts": rts, "htw": hw / tw, "bt": bf / (2.0 * tf)
    })
}
/// `slender(p, fy, E)`: what stops a check (E7/F3/F4), each null or `{ why, clause }`.
pub fn slender(p: &Value, fy: f64, e: f64) -> Value {
    let k = (e / fy).sqrt();
    let bt = f(p, "bt");
    let htw = f(p, "htw");
    let comp = if bt > 0.56 * k || htw > 1.49 * k { json!({ "why": "slender-compression", "clause": "E7" }) } else { Value::Null };
    let bend = if bt > 1.0 * k {
        json!({ "why": "slender-flange", "clause": "F3" })
    } else if htw > 3.76 * k {
        json!({ "why": "noncompact-web", "clause": "F4" })
    } else {
        Value::Null
    };
    json!({ "compression": comp, "bending": bend })
}
/// `tension(p, fy, fu, Ae)` → `{ phiPn, yielding, rupture, clause }`.
pub fn tension(p: &Value, fy: f64, fu: f64, ae: Option<f64>) -> Value {
    let yielding = 0.9 * fy * f(p, "A");
    let rupture = ae.map_or(f64::INFINITY, |a| 0.75 * fu * a);
    json!({
        "phiPn": yielding.min(rupture), "yielding": yielding,
        "rupture": if rupture.is_finite() { json!(rupture) } else { Value::Null },
        "clause": if rupture < yielding { "D2(b)" } else { "D2(a)" }
    })
}
/// `compression(p, fy, E, G, Lcy, Lcz, Lt)` → flexural/torsional buckling.
pub fn compression(p: &Value, fy: f64, e: f64, g: f64, lcy: f64, lcz: f64, lt: f64) -> Value {
    let feof = |klr: f64| std::f64::consts::PI * std::f64::consts::PI * e / (klr * klr);
    let fcrf = |fe: f64| if fy / fe <= 2.25 { (0.658f64).powf(fy / fe) * fy } else { 0.877 * fe };
    let klry = lcy / f(p, "rx");
    let klrz = lcz / f(p, "ry");
    let fey = feof(klry);
    let fez = feof(klrz);
    let fet = (std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Cw") / (lt * lt) + g * f(p, "J")) / (f(p, "Ix") + f(p, "Iy"));
    let cands = [("y", fey, klry), ("z", fez, klrz), ("t", fet, f64::NAN)];
    let mut best = cands[0];
    for c in cands {
        if c.1 < best.1 {
            best = c;
        }
    }
    let (mode, fe, klr) = best;
    let fcr = fcrf(fe);
    json!({
        "phiPn": 0.9 * fcr * f(p, "A"), "mode": mode, "Fe": fe, "Fcr": fcr,
        "KLr": if klr.is_finite() { json!(klr) } else { Value::Null },
        "KLry": klry, "KLrz": klrz, "Fey": fey, "Fez": fez, "Fet": fet
    })
}
/// `cb(M)` from the segment's moments `{ max, a, b, c }`.
pub fn cb(m: &Value) -> f64 {
    let (mx, a, b, c) = (f(m, "max"), f(m, "a"), f(m, "b"), f(m, "c"));
    if mx < 1e-9 { 1.0 } else { 12.5 * mx / (2.5 * mx + 3.0 * a + 4.0 * b + 3.0 * c) }
}
/// `flexureMajor(p, fy, E, Lb, Cb)` → major-axis flexure with LTB and FLB.
pub fn flexure_major(p: &Value, fy: f64, e: f64, lb: f64, cbv: f64) -> Value {
    let mp = fy * f(p, "Zx");
    let lp = 1.76 * f(p, "ry") * (e / fy).sqrt();
    let c = 1.0;
    let x = f(p, "J") * c / (f(p, "Sx") * f(p, "ho"));
    let lr = 1.95 * f(p, "rts") * e / (0.7 * fy) * (x + (x * x + 6.76 * (0.7 * fy / e).powi(2)).sqrt()).sqrt();
    let (mut mn, zone);
    if lb <= lp {
        mn = mp;
        zone = "plastic";
    } else if lb <= lr {
        mn = mp.min(cbv * (mp - (mp - 0.7 * fy * f(p, "Sx")) * (lb - lp) / (lr - lp)));
        zone = "inelastic";
    } else {
        let q = lb / f(p, "rts");
        let fcr = cbv * std::f64::consts::PI * std::f64::consts::PI * e / (q * q) * (1.0 + 0.078 * x * q * q).sqrt();
        mn = mp.min(fcr * f(p, "Sx"));
        zone = "elastic";
    }
    let k = (e / fy).sqrt();
    let lp2 = 0.38 * k;
    let lr2 = 1.0 * k;
    let mut flb = Value::Null;
    if f(p, "bt") > lp2 {
        let v = mp - (mp - 0.7 * fy * f(p, "Sx")) * (f(p, "bt") - lp2) / (lr2 - lp2);
        flb = json!(v);
        mn = mn.min(v);
    }
    json!({ "phiMn": 0.9 * mn, "Mp": mp, "Lp": lp, "Lr": lr, "zone": zone, "flb": flb, "Cb": cbv })
}
/// `flexureMinor(p, fy, E)` → minor-axis flexure (F6).
pub fn flexure_minor(p: &Value, fy: f64, e: f64) -> Value {
    let mp = (fy * f(p, "Zy")).min(1.6 * fy * f(p, "Sy"));
    let k = (e / fy).sqrt();
    let lp = 0.38 * k;
    let lr = 1.0 * k;
    let mut mn = mp;
    if f(p, "bt") > lp {
        mn = mp.min(fy * f(p, "Zy") - (fy * f(p, "Zy") - 0.7 * fy * f(p, "Sy")) * (f(p, "bt") - lp) / (lr - lp));
    }
    json!({ "phiMn": 0.9 * mn, "Mp": mp })
}
/// `cv(h_t, kv, fy, E)` (G2-3..G2-5).
pub fn cv(h_t: f64, kv: f64, fy: f64, e: f64) -> f64 {
    let a = (kv * e / fy).sqrt();
    if h_t <= 1.10 * a {
        1.0
    } else if h_t <= 1.37 * a {
        1.10 * a / h_t
    } else {
        1.51 * kv * e / (h_t * h_t * fy)
    }
}
/// `shearMajor(p, fy, E)` (G2).
pub fn shear_major(p: &Value, fy: f64, e: f64) -> Value {
    let aw = f(p, "d") * f(p, "tw");
    if f(p, "htw") <= 2.24 * (e / fy).sqrt() {
        return json!({ "phiVn": 0.6 * fy * aw, "phi": 1.0, "Cv": 1.0 });
    }
    let c = cv(f(p, "htw"), 5.0, fy, e);
    json!({ "phiVn": 0.9 * 0.6 * fy * aw * c, "phi": 0.9, "Cv": c })
}
/// `shearMinor(p, fy, E)` (G4).
pub fn shear_minor(p: &Value, fy: f64, e: f64) -> Value {
    let aw = 2.0 * f(p, "bf") * f(p, "tf");
    let c = cv(f(p, "bt"), 1.2, fy, e);
    json!({ "phiVn": 0.9 * 0.6 * fy * aw * c, "phi": 0.9, "Cv": c })
}
/// `interaction(Pr, Pc, Mrx, Mcx, Mry, Mcy)` (H1-1a / H1-1b).
pub fn interaction(pr: f64, pc: f64, mrx: f64, mcx: f64, mry: f64, mcy: f64) -> Value {
    let m = mrx / mcx + mry / mcy;
    let a = pr / pc;
    if a >= 0.2 { json!({ "ratio": a + 8.0 / 9.0 * m, "eq": "H1-1a" }) } else { json!({ "ratio": a / 2.0 + m, "eq": "H1-1b" }) }
}
pub fn _keep() -> f64 {
    max(0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn aisc_member_checks() {
        let shape = json!({ "d": 400.0, "bf": 200.0, "tw": 10.0, "tf": 16.0, "r": 12.0 });
        let sec = json!({ "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 });
        let p = props(&shape, &sec);
        assert!((p["ho"].as_f64().unwrap_or(0.0) - 384.0).abs() < 1e-9);
        assert!((p["hw"].as_f64().unwrap_or(0.0) - 344.0).abs() < 1e-9);
        assert!((p["Zx"].as_f64().unwrap_or(0.0) - 1589772.985598832).abs() < 1e-6);
        assert!((p["Zy"].as_f64().unwrap_or(0.0) - 330149.4287410683).abs() < 1e-6);
        assert!((p["Sx"].as_f64().unwrap_or(0.0) - 1600000.0).abs() < 1e-6);
        assert!((p["Sy"].as_f64().unwrap_or(0.0) - 210000.0).abs() < 1e-6);
        assert!((p["Cw"].as_f64().unwrap_or(0.0) - 774144000000.0).abs() < 1e-3);
        assert!((p["rx"].as_f64().unwrap_or(0.0) - 188.56180831641268).abs() < 1e-9);
        assert!((p["ry"].as_f64().unwrap_or(0.0) - 48.3045891539648).abs() < 1e-9);
        assert!((p["rts"].as_f64().unwrap_or(0.0) - 50.19960159204453).abs() < 1e-9);
        let sl = slender(&p, 345.0, 200000.0);
        assert_eq!(sl["compression"], Value::Null);
        assert_eq!(sl["bending"], Value::Null);
        let t = tension(&p, 345.0, 450.0, None);
        assert_eq!(t["phiPn"].as_f64(), Some(2794500.0));
        assert_eq!(t["clause"], json!("D2(a)"));
        let c = compression(&p, 345.0, 200000.0, 77000.0, 4000.0, 4000.0, 4000.0);
        assert!((c["phiPn"].as_f64().unwrap_or(0.0) - 1692195.749650414).abs() < 1e-6);
        assert_eq!(c["mode"], json!("z"));
        assert!((c["Fe"].as_f64().unwrap_or(0.0) - 287.8634616984397).abs() < 1e-9);
        assert!((c["Fcr"].as_f64().unwrap_or(0.0) - 208.9130555123968).abs() < 1e-9);
        let cbv = cb(&json!({ "max": 100.0, "a": 80.0, "b": 60.0, "c": 40.0 }));
        assert!((cbv - 1.4705882352941178).abs() < 1e-12);
        let fm = flexure_major(&p, 345.0, 200000.0, 2000.0, cbv);
        assert!((fm["phiMn"].as_f64().unwrap_or(0.0) - 493624512.0284373).abs() < 1e-3);
        assert_eq!(fm["zone"], json!("plastic"));
        assert!((fm["Lp"].as_f64().unwrap_or(0.0) - 2046.9465889866915).abs() < 1e-6);
        assert!((fm["Lr"].as_f64().unwrap_or(0.0) - 5959.706821364832).abs() < 1e-6);
        let fmin = flexure_minor(&p, 345.0, 200000.0);
        assert!((fmin["phiMn"].as_f64().unwrap_or(0.0) - 102511397.62410171).abs() < 1e-3);
        let smaj = shear_major(&p, 345.0, 200000.0);
        assert_eq!(smaj["phiVn"].as_f64(), Some(828000.0));
        let smin = shear_minor(&p, 345.0, 200000.0);
        assert!((smin["phiVn"].as_f64().unwrap_or(0.0) - 1192320.0).abs() < 1e-6);
        let i1 = interaction(100000.0, 1000000.0, 5e7, 2e8, 1e7, 5e7);
        assert_eq!(i1["ratio"].as_f64(), Some(0.5));
        assert_eq!(i1["eq"], json!("H1-1b"));
        let i2 = interaction(300000.0, 1000000.0, 5e7, 2e8, 1e7, 5e7);
        assert!((i2["ratio"].as_f64().unwrap_or(0.0) - 0.7).abs() < 1e-12);
        assert_eq!(i2["eq"], json!("H1-1a"));
    }
}
