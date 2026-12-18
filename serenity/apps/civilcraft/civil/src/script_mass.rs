//! The script ops of `massing.js` (`mass.*`) and `zoning.js` (`zone.*`), for the call-script runner and tests.

use crate::geo::P2;
use crate::geo::read_p2s;
use crate::js::{J, arr, fin, numf};
use crate::massing::{self, Mass};
use crate::script::{Call, Registry};
use crate::zoning::{self, Zone};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn read_mass(v: Option<&Value>) -> Option<Mass> {
    massing::clean_mass(v?, "ft")
}
fn read_masses(v: Option<&Value>) -> Vec<Mass> {
    arr(v).iter().filter_map(|x| massing::clean_mass(x, "ft")).collect()
}
fn read_zone(v: Option<&Value>) -> Option<Zone> {
    zoning::clean_zone(v?, "ft")
}
fn read_parcel_pts(v: Option<&Value>) -> Vec<crate::parcels::Corner> {
    crate::parcels::read_parcel(v.unwrap_or(&Value::Null)).pts
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        // ---- massing ----
        "mass.cleanMass" => {
            let units = c.args.get(1).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(massing::clean_mass(c.arg(0).unwrap_or(&Value::Null), units).map_or(Value::Null, |m| m.j())))
        }
        "mass.area" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| massing::mass_area(&m).j()))),
        "mass.gfa" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| massing::mass_gfa(&m).j()))),
        "mass.height" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| massing::mass_height(&m).j()))),
        "mass.setHeight" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| massing::set_height(&m, c.num(1)).j()))),
        "mass.levels" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| massing::levels(&m, c.num(1)).j()))),
        "mass.centroid" => {
            let pts = read_p2s(c.arg(0));
            Some(Ok(massing::centroid(&pts).j()))
        }
        "mass.triangulate" => {
            let pts = read_p2s(c.arg(0));
            let idx: Vec<usize> = massing::triangulate(&pts);
            Some(Ok(Value::Array(idx.into_iter().map(|i| json!(i)).collect())))
        }
        "mass.mesh" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| {
            let z0 = c.num(1);
            let zb = c.args.get(2).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(z0);
            massing::mass_mesh(&m, z0, zb).j()
        }))),
        "mass.planItems" => Some(Ok(read_mass(c.arg(0)).map_or(json!(null), |m| {
            let o = c.arg(1);
            let units = o.and_then(|o| o.get("units")).and_then(Value::as_str).unwrap_or("ft");
            let upm = o.and_then(|o| o.get("unitPerMm")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0);
            massing::plan_items(&m, units, upm).j()
        }))),
        "mass.groundUnder" => {
            let Some(m) = read_mass(c.arg(0)) else { return Some(Ok(Value::Null)) };
            let sname = c.str(1);
            let Some(surf) = reg.get::<crate::tin::Surface>(sname) else {
                return Some(Err(format!("mass.groundUnder: no surface {sname}")));
            };
            let cells = c
                .arg(2)
                .and_then(|o| o.get("cells"))
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 1.0)
                .and_then(crate::js::usize_of)
                .unwrap_or(40);
            let g = massing::ground_under(&m, &|x, y| surf.elevation_at(x, y, 1e-6), cells.min(400));
            Some(Ok(g.map_or(Value::Null, |g| g.j())))
        }
        "mass.measure" => {
            let Some(m) = read_mass(c.arg(0)) else { return Some(Ok(Value::Null)) };
            let sname = c.str(1);
            let Some(surf) = reg.get::<crate::tin::Surface>(sname) else { return Some(Err(format!("mass.measure: no surface {sname}"))) };
            let g = massing::ground_under(&m, &|x, y| surf.elevation_at(x, y, 1e-6), 40);
            let z0 = massing::base_level(&m, g.as_ref());
            let (fill, cut) = massing::base_volumes(g.as_ref(), z0);
            let zb = g.as_ref().map_or(z0, |g| g.min.min(z0));
            Some(Ok(json!({
                "ground": g.as_ref().map(J::j), "z0": z0, "zBottom": zb, "fill": fill, "cut": cut,
                "levels": massing::levels(&m, z0),
            })))
        }
        // ---- zoning ----
        "zone.cleanZone" => {
            let units = c.args.get(1).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(zoning::clean_zone(c.arg(0).unwrap_or(&Value::Null), units).map_or(Value::Null, |z| z.j())))
        }
        "zone.lotRing" => {
            let pts = read_parcel_pts(c.arg(0));
            let ring: Vec<Value> = zoning::lot_ring(&pts).into_iter().map(|p| json!({ "x": p.x, "y": p.y, "course": p.course })).collect();
            Some(Ok(Value::Array(ring)))
        }
        "zone.courseSetbacks" => {
            let pts = read_parcel_pts(c.arg(0));
            let Some(z) = read_zone(c.arg(1)) else { return Some(Ok(Value::Null)) };
            Some(Ok(zoning::course_setbacks(&pts, &z).j()))
        }
        "zone.envelope" => {
            let pts = read_parcel_pts(c.arg(0));
            let Some(z) = read_zone(c.arg(1)) else { return Some(Ok(Value::Null)) };
            Some(Ok(zoning::envelope(&pts, &z).j()))
        }
        "zone.allowedHeight" => {
            let pts = read_parcel_pts(c.arg(0));
            let Some(z) = read_zone(c.arg(1)) else { return Some(Ok(Value::Null)) };
            let foot: Vec<P2> = arr(c.arg(2)).iter().map(|p| P2 { x: numf(p.get("x")), y: numf(p.get("y")) }).collect();
            let (height, by, at) = zoning::allowed_height(&pts, &z, &foot);
            Some(Ok(json!({ "height": height, "by": by, "at": at })))
        }
        "zone.insideArea" => {
            let poly: Option<Vec<P2>> = c.arg(0).filter(|v| v.is_array()).map(|v| read_p2s(Some(v)));
            let pts = read_p2s(c.arg(1));
            Some(Ok(zoning::inside_area(poly.as_deref(), &pts).j()))
        }
        "zone.checkMasses" => {
            let pts = read_parcel_pts(c.arg(0));
            let Some(z) = read_zone(c.arg(1)) else { return Some(Ok(Value::Null)) };
            Some(Ok(zoning::check_masses(&pts, &z, &read_masses(c.arg(2)))))
        }
        "zone.mitreInset" => {
            let ring: Vec<P2> = arr(c.arg(0)).iter().map(|p| P2 { x: numf(p.get("x")), y: numf(p.get("y")) }).collect();
            let per: Vec<f64> = arr(c.arg(1)).iter().map(|v| fin(Some(v)).unwrap_or(f64::NAN)).collect();
            let (poly, problem) = zoning::mitre_inset(&ring, &per);
            Some(Ok(json!({ "poly": poly.j(), "problem": problem })))
        }
        _ => None,
    }
}
