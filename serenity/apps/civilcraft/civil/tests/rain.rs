//! rain.js (C12) part 1: the DEM grid, painting, the Priority-Flood depressions, rainfall helpers and the
//! alternating-block design storm — against the reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::rain::{
    Dem, G, alternating_block, cell_at, dem_from_grid, dem_from_surface, dem_json, depressions_json, find_depressions, hyeto_depth, paint,
    rain_at,
};
use cc_civil::tin::Surface;
use serde_json::{Value, json};

fn pj(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

/// A plane z = 10 + 0.1 x + 0.2 y over [0, 100] × [0, 50] (the two triangles).
fn plane_surface() -> Surface {
    let x = vec![0.0, 100.0, 100.0, 0.0];
    let y = vec![0.0, 0.0, 100.0, 100.0];
    let z = vec![10.0, 20.0, 40.0, 30.0];
    Surface::new(x, y, z, vec![0, 1, 2, 0, 2, 3], 0.0, 0.0)
}

const WANT_DEP_PYR_PONDS: &str =
    r#"[{"id":0,"cells":361,"area":361,"volume":493.9999999999997,"maxDepth":2,"sill":2,"x":10.5,"y":10.5,"low":0}]"#;
const WANT_DEP_PYR_FILL_UNIQUE: &str = r#"[2]"#;
const WANT_DEP_PYR_LABEL: &str = r#"[-1,0,-1,441]"#;
const WANT_PYR_DEM: &str = r#"{"nx":21,"ny":21,"cell":1,"cellM":1,"unit":1,"x0":0,"y0":0,"zlen":441,"blocklen":441,"n":null,"loss":null}"#;
const WANT_CELL_AT: &str = r#"[0,440,-1,-1,220]"#;
const WANT_DEP_MIX: &str = r#"{"filled":[null,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,null,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10],"label":[-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,0,0,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1],"ponds":[{"id":0,"cells":2,"area":8,"volume":16,"maxDepth":2,"sill":10,"x":0,"y":0,"low":8},{"id":1,"cells":1,"area":4,"volume":12,"maxDepth":3,"sill":10,"x":0,"y":0,"low":7}]}"#;
const WANT_DEM_MIX: &str = r#"{"nx":9,"ny":5,"cell":6,"cellM":2,"unit":3,"x0":100,"y0":200}"#;
const WANT_PAINT_N: &str = r#"9"#;
const WANT_PAINT_B: &str = r#"20"#;
const WANT_PAINT_BAD: &str = r#"0"#;
const WANT_PAINT_LOSS: &str = r#"9"#;
const WANT_PAINT_SHORT: &str = r#"0"#;
const WANT_PAINT_DEM: &str = r#"{"n":[null,null,null,null,null,null,null,null,null,null,null,0.05,0.05,0.05,null,null,null,null,null,null,null,0.05,0.05,0.05,null,null,null,null,null,null,null,0.05,0.05,0.05,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null],"block":[1,1,0,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,0,0,0,0,0,0,1,1,1,1,0,0,0,0,0,0,1,1,1,1,0,0,0,0,0,0,1,1,1,1],"loss":[null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,2.5,2.5,2.5,null,null,null,null,null,null,null,2.5,2.5,2.5,null,null,null,null,null,null,null,2.5,2.5,2.5,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null],"countN":9,"countL":9}"#;
const WANT_RAIN_NUM: &str = r#"[50,50]"#;
const WANT_RAIN_ARR: &str = r#"[0,10,10,20,0,0,0]"#;
const WANT_HYETO: &str = r#"[30,5,3.3333333333333335,1.6666666666666667,0]"#;
const WANT_ALT: &str = r#"[[{"t":0,"i":10.807919572264097},{"t":5,"i":13.35426471654506},{"t":10,"i":17.4351523677216},{"t":15,"i":24.87097086787277},{"t":20,"i":41.74384710896769},{"t":25,"i":103.1263156552487},{"t":30,"i":60.72446261709847},{"t":35,"i":31.32743291886348},{"t":40,"i":20.529650031592638},{"t":45,"i":15.130445728298653},{"t":50,"i":11.947431277698982},{"t":55,"i":9.867573483865243}],[{"t":0,"i":24.87097086787277},{"t":5,"i":41.74384710896769},{"t":10,"i":103.1263156552487},{"t":15,"i":60.72446261709847},{"t":20,"i":31.32743291886348},{"t":25,"i":20.529650031592638}],[{"t":0,"i":10}],[{"t":0,"i":12}]]"#;
const WANT_SURF_FT: &str = r#"{"nx":5,"ny":5,"cell":20,"cellM":6.096,"unit":3.280839895013123,"x0":0,"y0":0,"z":[3.9624,4.572,5.1816,5.7912,6.4008,5.1816,5.7912,6.4008,7.010400000000001,7.62,6.4008,7.010400000000001,7.62,8.2296,8.8392,7.62,8.2296,8.8392,9.4488,10.0584,8.8392,9.4488,10.0584,10.668000000000001,11.277600000000001],"block":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"n":null,"loss":null}"#;
const WANT_SURF_M: &str =
    r#"{"nx":2,"ny":2,"cell":20,"cellM":20,"unit":1,"x0":0,"y0":0,"z":[13,null,17,null],"block":[0,0,0,0],"n":null,"loss":null}"#;
const WANT_SURF_AUTO_HEAD: &str = r#"{"nx":200,"ny":200,"cell":0.5,"cellM":0.5,"unit":1,"x0":0,"y0":0}"#;
const WANT_SURF_AUTO_Z: &str = r#"[10.075000000000001,10.125,39.925000000000004,40000]"#;
const WANT_SURF_MAXCELLS: &str = r#"{"nx":9,"ny":9,"cell":11.11111111111111,"z0":11.666666666666666,"zlast":38.33333333333333}"#;
const WANT_SURF_NONE: &str = r#"[null,null]"#;

#[test]
fn the_rain_grid_paint_depressions_and_design_storm() {
    assert_eq!(G, 9.80665);
    // ---- demFromGrid + cellAt
    let n = 21usize;
    let mut z = vec![0.0f64; n * n];
    for j in 0..n {
        for i in 0..n {
            z[j * n + i] = 0.1 * (i as f64 - 10.0).abs().max((j as f64 - 10.0).abs());
        }
    }
    for k in 0..n {
        z[k] = 2.0;
        z[(n - 1) * n + k] = 2.0;
        z[k * n] = 2.0;
        z[k * n + n - 1] = 2.0;
    }
    let dem = dem_from_grid(z.clone(), n, n, 1.0, 0.0, 0.0, 1.0);
    let demj = dem_json(&dem);
    let mut head = serde_json::Map::new();
    for k in ["nx", "ny", "cell", "cellM", "unit", "x0", "y0"] {
        head.insert(k.into(), demj[k].clone());
    }
    head.insert("zlen".into(), json!(dem.z.len()));
    head.insert("blocklen".into(), json!(dem.block.len()));
    head.insert("n".into(), Value::Null);
    head.insert("loss".into(), Value::Null);
    near_same(&Value::Object(head), &pj(WANT_PYR_DEM), 1e-12, "demFromGrid");
    let cats = json!([
        cell_at(&dem, 0.5, 0.5),
        cell_at(&dem, 20.5, 20.5),
        cell_at(&dem, -0.1, 5.0),
        cell_at(&dem, 21.0, 5.0),
        cell_at(&dem, 10.0, 10.0)
    ]);
    same(&cats, &pj(WANT_CELL_AT), "cellAt");
    // ---- findDepressions: the pyramid basin fills to the 2.0 rim (one pond of 361 cells, 494 m³)
    let dep = find_depressions(&dem, Some(0.001));
    let dj = depressions_json(&dep);
    near_same(&dj["ponds"], &pj(WANT_DEP_PYR_PONDS), 1e-9, "pyramid pond");
    let mut uniq: Vec<f64> = Vec::new();
    for x in &dep.filled {
        if x.is_finite() && !uniq.iter().any(|u| *u == *x) {
            uniq.push(*x);
        }
    }
    uniq.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    near_same(&json!(uniq), &pj(WANT_DEP_PYR_FILL_UNIQUE), 1e-12, "pyramid filled unique");
    let lbl = json!([dep.label[0], dep.label[21 * 10 + 10], dep.label[10], dep.label.len()]);
    same(&lbl, &pj(WANT_DEP_PYR_LABEL), "pyramid labels");
    assert_eq!(dep.ponds.len(), 1);
    assert!((dep.ponds[0].volume - 494.0).abs() < 1e-9, "pond volume by hand to the 2.0 rim");
    assert!((dep.ponds[0].sill - 2.0).abs() < 1e-12, "sill");
    // ---- the mixed grid: a pit on a slope, NaN holes, x0 / y0 / unit
    let nx = 9usize;
    let ny = 5usize;
    let mut zm = vec![10.0f64; nx * ny];
    zm[nx + 1] = 8.0;
    zm[nx + 2] = 8.0;
    zm[3 * nx + 6] = 7.0;
    zm[2 * nx + 3] = f64::NAN;
    zm[0] = f64::NAN;
    let demm = dem_from_grid(zm, nx, ny, 2.0, 100.0, 200.0, 3.0);
    let dm = depressions_json(&find_depressions(&demm, Some(0.5)));
    near_same(&dm, &pj(WANT_DEP_MIX), 1e-9, "mixed depressions");
    let hm =
        json!({ "nx": demm.nx, "ny": demm.ny, "cell": demm.cell, "cellM": demm.cell_m, "unit": demm.unit, "x0": demm.x0, "y0": demm.y0 });
    near_same(&hm, &pj(WANT_DEM_MIX), 1e-12, "dem header x0 y0 unit");
    // ---- paint
    let mut pdem = dem_from_grid(vec![5.0; 100], 10, 10, 2.0, 0.0, 0.0, 1.0);
    let poly = |x0: f64, y0: f64, x1: f64, y1: f64| json!([{ "x": x0, "y": y0 }, { "x": x1, "y": y0 }, { "x": x1, "y": y1 }, { "x": x0, "y": y1 }]);
    assert_eq!(paint(&mut pdem, &poly(2.0, 2.0, 8.0, 8.0), "n", 0.05), pj(WANT_PAINT_N).as_u64().unwrap_or(0) as usize, "paint n count");
    assert_eq!(
        paint(&mut pdem, &json!([poly(0.0, 0.0, 4.0, 4.0), poly(12.0, 12.0, 20.0, 20.0)]), "block", 1.0),
        pj(WANT_PAINT_B).as_u64().unwrap_or(0) as usize,
        "paint block count"
    );
    let bad = paint(&mut pdem, &poly(0.0, 0.0, 4.0, 4.0), "other", 1.0);
    assert_eq!(bad as f64, pj(WANT_PAINT_BAD).as_f64().unwrap_or(-1.0), "unknown field");
    assert_eq!(
        paint(&mut pdem, &poly(6.0, 6.0, 12.0, 12.0), "loss", 2.5),
        pj(WANT_PAINT_LOSS).as_u64().unwrap_or(0) as usize,
        "paint loss count"
    );
    let pd = json!({
        "n": pdem.n.as_ref().unwrap().iter().map(|x| if x.is_finite() { json!(x) } else { Value::Null }).collect::<Vec<Value>>(),
        "block": pdem.block.iter().map(|x| json!(x)).collect::<Vec<Value>>(),
        "loss": pdem.loss.as_ref().unwrap().iter().map(|x| if x.is_finite() { json!(x) } else { Value::Null }).collect::<Vec<Value>>(),
        "countN": pdem.n.as_ref().unwrap().iter().filter(|x| !x.is_nan()).count(),
        "countL": pdem.loss.as_ref().unwrap().iter().filter(|x| !x.is_nan()).count()
    });
    near_same(&pd, &pj(WANT_PAINT_DEM), 1e-12, "paint dem arrays");
    let short = paint(&mut pdem, &json!([{ "x": 0.0, "y": 0.0 }, { "x": 4.0, "y": 4.0 }]), "block", 1.0);
    assert_eq!(short as f64, pj(WANT_PAINT_SHORT).as_f64().unwrap_or(-1.0), "a polygon with two points is skipped");
    // ---- rainAt / hyetoDepth / alternatingBlock
    let rn = json!([rain_at(&json!(50), 0.0), rain_at(&json!(50), 100.0)]);
    near_same(&rn, &pj(WANT_RAIN_NUM), 1e-12, "rainAt number");
    let hy = json!([{ "t": 0, "i": 10 }, { "t": 10, "i": 20 }, { "t": 20, "i": 0 }]);
    let ra = json!([
        rain_at(&hy, -1.0),
        rain_at(&hy, 0.0),
        rain_at(&hy, 9.9),
        rain_at(&hy, 10.0),
        rain_at(&hy, 25.0),
        rain_at(&json!([]), 5.0),
        rain_at(&Value::Null, 5.0)
    ]);
    near_same(&ra, &pj(WANT_RAIN_ARR), 1e-12, "rainAt array");
    let hd = json!([
        hyeto_depth(&json!(30), 60.0),
        hyeto_depth(&hy, 30.0),
        hyeto_depth(&hy, 15.0),
        hyeto_depth(&hy, 10.0),
        hyeto_depth(&json!([]), 15.0)
    ]);
    near_same(&hd, &pj(WANT_HYETO), 1e-12, "hyetoDepth");
    let idf = |t: f64| 900.0 / (t + 10.0).powf(0.8);
    let alt = json!([
        alternating_block(&idf, 60.0, 5.0),
        alternating_block(&idf, 30.0, 5.0),
        alternating_block(&|_t| 10.0, 5.0, 5.0),
        alternating_block(&|_t| 12.0, 1.0, 5.0)
    ]);
    near_same(&alt, &pj(WANT_ALT), 1e-9, "alternatingBlock");
    let blocks = alternating_block(&idf, 60.0, 5.0);
    let sum_i: f64 = blocks.as_array().unwrap().iter().map(|r| r["i"].as_f64().unwrap_or(0.0) * 5.0 / 60.0).sum();
    let want_depth = idf(60.0) * 60.0 / 60.0;
    assert!((sum_i - want_depth).abs() < 1e-9, "the alternating blocks sum to the IDF depth: {sum_i} vs {want_depth}");
    // ---- demFromSurface (the plane surface; the JS oracle used the same plane as a fake surface)
    let surf = plane_surface();
    let ft = dem_from_surface(Some(&surf), Some(20.0), "ft", None, 4e6, None).expect("surface dem ft");
    near_same(&dem_json(&ft), &pj(WANT_SURF_FT), 1e-9, "demFromSurface ft");
    let mask = |x: f64, _y: f64| x < 30.0;
    let m = dem_from_surface(Some(&surf), Some(20.0), "m", Some((0.0, 0.0, 40.0, 40.0)), 4e6, Some(&mask)).expect("surface dem m");
    near_same(&dem_json(&m), &pj(WANT_SURF_M), 1e-9, "demFromSurface m with bounds and mask");
    let auto = dem_from_surface(Some(&surf), None, "m", None, 4e6, None).expect("surface dem auto");
    let auto_j = dem_json(&auto);
    let ah =
        json!({ "nx": auto.nx, "ny": auto.ny, "cell": auto.cell, "cellM": auto.cell_m, "unit": auto.unit, "x0": auto.x0, "y0": auto.y0 });
    near_same(&ah, &pj(WANT_SURF_AUTO_HEAD), 1e-9, "demFromSurface auto head");
    let az = json!([auto_j["z"][0], auto_j["z"][1], auto_j["z"][auto.z.len() - 1], auto.z.len()]);
    near_same(&az, &pj(WANT_SURF_AUTO_Z), 1e-9, "demFromSurface auto z samples");
    let mc = dem_from_surface(Some(&surf), Some(1.0), "m", None, 100.0, None).expect("surface dem maxcells");
    let mcj = json!({ "nx": mc.nx, "ny": mc.ny, "cell": mc.cell, "z0": mc.z[0], "zlast": mc.z[mc.z.len() - 1] });
    near_same(&mcj, &pj(WANT_SURF_MAXCELLS), 1e-9, "demFromSurface maxCells coarsening");
    let zero = Surface::new(vec![0.0, 0.0, 0.0], vec![0.0, 10.0, 5.0], vec![0.0, 0.0, 0.0], vec![0, 1, 2], 0.0, 0.0);
    assert!(dem_from_surface(None, Some(5.0), "ft", None, 4e6, None).is_none(), "no surface: null");
    assert!(dem_from_surface(Some(&zero), None, "ft", Some((0.0, 0.0, 0.0, 10.0)), 4e6, None).is_none(), "zero width: null");
    same(&json!([Value::Null, Value::Null]), &pj(WANT_SURF_NONE), "demFromSurface null cases");
    let _: Option<Dem> = None;
}
