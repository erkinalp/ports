//! The script ops of `terrain-section.js` (`ts.*`) and `platform.js` (`plat.*`) for the call-script runner.

use crate::geo::{P2, read_p2, read_p2s};
use crate::js::{J, arr, string_of, usize_of};
use crate::platform as pf;
use crate::script::{Call, Registry};
use crate::sections::OZ;
use crate::terrain_section as ts;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn pts(v: Option<&Value>) -> Vec<P2> {
    read_p2s(v)
}
fn pj(p: &[P2]) -> Value {
    Value::Array(p.iter().map(|q| q.j()).collect())
}
fn regions(v: Option<&Value>) -> Option<Vec<Vec<P2>>> {
    v.filter(|v| v.is_array()).map(|v| arr(Some(v)).iter().map(|poly| pts(Some(poly))).collect())
}
fn oz_runs(v: Option<&Value>) -> Vec<Vec<OZ>> {
    arr(v)
        .iter()
        .map(|r| {
            arr(Some(r))
                .iter()
                .map(|p| OZ {
                    o: p.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    z: p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                })
                .collect()
        })
        .collect()
}
fn ground_opts(o: Option<&Value>, cell_default: Option<f64>) -> crate::ground_classify::GroundOpts {
    let cell = o.and_then(|o| o.get("cell")).and_then(Value::as_f64).filter(|v| v.is_finite()).or(cell_default).unwrap_or(f64::NAN);
    let f = |k: &str| o.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite());
    crate::ground_classify::GroundOpts {
        cell,
        max_object: f("maxObject"),
        slope: f("slope"),
        initial_height: f("initialHeight"),
        max_height: f("maxHeight"),
        low_noise: f("lowNoise"),
        max_cells: f("maxCells"),
    }
}

fn surf<'a>(reg: &'a Registry, c: &Call, i: usize, op: &str) -> Result<&'a crate::tin::Surface, String> {
    let name = c.str(i);
    reg.get::<crate::tin::Surface>(name).ok_or_else(|| format!("{op}: no surface {name}"))
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "ts.lineLength" => Some(Ok(json!(ts::line_length(&pts(c.arg(0)))))),
        "ts.pointAt" => Some(Ok(ts::point_at(&pts(c.arg(0)), c.num(1)))),
        "ts.locateOn" => Some(Ok(ts::locate_on(&pts(c.arg(0)), read_p2(c.arg(1).unwrap_or(&Value::Null))).unwrap_or(Value::Null))),
        "ts.crossing" => Some(Ok(ts::crossing(&pts(c.arg(0)), &pts(c.arg(1))).unwrap_or(Value::Null))),
        "ts.squareAcross" => Some(Ok(pj(&ts::square_across(&pts(c.arg(0)), c.num(1), c.num(2), c.num(3))))),
        "ts.cutSection" => {
            let s = match surf(reg, c, 0, "ts.cutSection") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let line = pts(c.arg(1));
            let origin = c.arg(2).and_then(|o| o.get("origin")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            Some(Ok(ts::cut_section(s, &line, origin).j()))
        }
        "ts.zAt" => Some(Ok(ts::z_at(&oz_runs(c.arg(0)), c.num(1)).map_or(Value::Null, crate::js::jnum))),
        "ts.lowest" => Some(Ok(ts::lowest(&oz_runs(c.arg(0))).unwrap_or(Value::Null))),
        "ts.flatten" => Some(Ok(Value::Array(ts::flatten(&oz_runs(c.arg(0))).into_iter().map(|p| p.j()).collect()))),
        "plat.depthMap" => {
            let g = match surf(reg, c, 0, "plat.depthMap") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let d = match surf(reg, c, 1, "plat.depthMap") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let o = c.arg(2);
            let cell = o.and_then(|o| o.get("cell")).and_then(Value::as_f64).unwrap_or(0.0);
            let regs = regions(o.and_then(|o| o.get("region")));
            let bounds = o.and_then(|o| o.get("bounds")).and_then(Value::as_array).filter(|a| a.len() == 4).map(|a| {
                [
                    a.first().and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(3).and_then(Value::as_f64).unwrap_or(f64::NAN),
                ]
            });
            let max_cells = o.and_then(|o| o.get("maxCells")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(4e6);
            Some(Ok(pf::depth_map(g, d, cell, regs.as_deref(), bounds, max_cells)))
        }
        "plat.depthClasses" => {
            let map = c.arg(0).cloned().unwrap_or(Value::Null);
            let step = c.arg(1).and_then(|o| o.get("step")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            Some(Ok(pf::depth_classes(&map, step).j()))
        }
        "plat.classOf" => {
            let map = c.arg(0).cloned().unwrap_or(Value::Null);
            let step = c.arg(1).and_then(|o| o.get("step")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            let dz = c.arg(2).and_then(Value::as_f64).unwrap_or(f64::NAN);
            Some(Ok(json!(pf::depth_classes(&map, step).class_of(dz))))
        }
        "plat.spotLevels" => {
            let g = match surf(reg, c, 0, "plat.spotLevels") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let d = match surf(reg, c, 1, "plat.spotLevels") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let o = c.arg(2);
            let spacing = o.and_then(|o| o.get("spacing")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            let regs = regions(o.and_then(|o| o.get("region")));
            let bounds = o.and_then(|o| o.get("bounds")).and_then(Value::as_array).filter(|a| a.len() == 4).map(|a| {
                [
                    a.first().and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN),
                    a.get(3).and_then(Value::as_f64).unwrap_or(f64::NAN),
                ]
            });
            Some(Ok(Value::Array(pf::spot_levels(g, d, spacing, regs.as_deref(), bounds))))
        }
        "plat.planePad" => {
            let pv = arr(c.arg(0)).to_vec();
            let o = c.arg(1);
            let at = read_p2(o.and_then(|o| o.get("at")).unwrap_or(&Value::Null));
            let z = o.and_then(|o| o.get("z")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let dir = o.and_then(|o| o.get("dir")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let grade = o.and_then(|o| o.get("grade")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            Some(Ok(Value::Array(pf::plane_pad(&pv, at, z, dir, grade))))
        }
        "plat.rampPad" => {
            let a = read_p2(c.arg(0).unwrap_or(&Value::Null));
            let b = read_p2(c.arg(1).unwrap_or(&Value::Null));
            Some(Ok(pf::ramp_pad(a, b, c.num(2), c.num(3), c.num(4))))
        }
        "plat.cleanSectionLines" => {
            let list = c.arg(0).cloned().unwrap_or(Value::Null);
            let prefix = c.arg(1).and_then(Value::as_str).unwrap_or("sl").to_string();
            let mut n = 0usize;
            let out = pf::clean_section_lines(Some(&list), || {
                n += 1;
                format!("{prefix}{n}")
            });
            Some(Ok(Value::Array(out)))
        }
        "plat.polylineSpans" => {
            let line = pts(c.arg(0));
            let regs = regions(c.arg(1)).unwrap_or_default();
            Some(Ok(json!(pf::polyline_spans(&line, &regs))))
        }
        "plat.freeSection" => {
            let g = match surf(reg, c, 0, "plat.freeSection") {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let dname = c.arg(1).and_then(Value::as_str);
            let d = match dname {
                Some(n) if !n.is_empty() => match reg.get::<crate::tin::Surface>(n) {
                    Some(s) => Some(s),
                    None => return Some(Err(format!("plat.freeSection: no surface {n}"))),
                },
                _ => None,
            };
            let line = pts(c.arg(2));
            let regs = regions(c.arg(3).and_then(|o| o.get("regions")));
            Some(Ok(pf::free_section(g, d, &line, regs.as_deref())))
        }
        "plat.freeSectionCsv" => {
            let sec = c.arg(0).cloned().unwrap_or(Value::Null);
            let units = c.arg(1).and_then(|o| o.get("units")).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(Value::String(pf::free_section_csv(&sec, units))))
        }
        "gc.classifyGround" => {
            let pts = crate::geo::read_p3s(c.arg(0));
            let o = c.arg(1);
            let opts = ground_opts(o, None);
            match crate::ground_classify::classify_ground(&pts, &opts) {
                Ok(r) => Some(Ok(r.j())),
                Err(e) => Some(Err(e.message())),
            }
        }
        "plat.freeSectionSvg" => {
            let sec = c.arg(0).cloned().unwrap_or(Value::Null);
            let o = c.arg(1);
            let units = o.and_then(|o| o.get("units")).and_then(Value::as_str).unwrap_or("ft");
            let vexag = o.and_then(|o| o.get("vexag")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            let width = o.and_then(|o| o.get("width")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(900.0);
            let height = o.and_then(|o| o.get("height")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(360.0);
            Some(Ok(Value::String(pf::free_section_svg(&sec, units, vexag, width, height))))
        }
        _ => None,
    }
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> usize {
    let _ = (string_of(v), usize_of(0.0));
    0
}
