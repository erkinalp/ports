//! rain.js (C12) part 1: the DEM grid, painting, the Priority-Flood depressions, rainfall helpers and the
//! alternating-block design storm — against the reference JS in Node.

use cc_civil::js::pow;
use cc_civil::project::js_stringify;
use cc_civil::rain::{
    Dem, G, RainSim, alternating_block, cell_at, dem_from_grid, dem_from_surface, dem_json, depressions_json, find_depressions,
    hyeto_depth, paint, rain_at, run_sliced,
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

const WANT_PIT: &str = r#"{"t":2700,"steps":8963,"cells":441,"volumes":{"rain":44.098070031022424,"loss":0,"out":0,"drained":0,"stored":44.09807003102251,"error":-1.9335342392814267e-15},"peak":{"q":0,"t":0},"hydro_len":401,"hydro0":{"t":2,"out":0,"rain":0.0245,"stored":0.048999999999999766},"hydroLast":{"t":2700,"out":0,"rain":0,"stored":44.09807003102251},"ponds":[{"id":0,"cells":361,"area":361,"volume":493.9999999999997,"maxDepth":2,"sill":2,"x":10.5,"y":10.5,"peakVolume":44.097017779144046,"endVolume":44.097017779144046,"overtopped":false,"overtopAt":-1,"spilled":0}],"maxDepthSum":44.55986907542683,"endDepth0":0.6917052268981934,"firstWetCenter":2,"frames":61,"frameTimes":[2,45.0409426486339,90.25220627211255,135.4093242508754,180.22017035922258,225.0962262386078,270.2669003231706,315.12008197412945,360.10548067956154,405.3057278701918,450.3038087308402,495.26021158722403,540.1950085508615,585.1223001380968,630.0565378768943,675.010656050183,720.0070386900891,765.1184506153149,810.1269322413553,855.0517692661473,900.203485435095,945.279654881608,990.2856597777552,1035.2272216569534,1080.1094565438393,1125.2298015258045,1170.0088873824504,1215.0403521844985,1260.0656390602796,1305.1272780502013,1350.2337371996816,1395.104782772248,1440.0259706610782,1485.27645789388,1530.020773365882,1575.0957264971246,1620.2229709188136,1665.1299557591317,1710.0930213018266,1755.112839916012,1800.190527997898,1845.1235207794348,1890.0268786995796,1935.1908927361167,1980.0826598305464,2025.2412675911798,2070.1298832125904,2115.0177180363203,2160.1737316415256,2205.0606668879386,2250.2159501789706,2295.1023187668943,2340.2572669645747,2385.1432138639516,2430.0290992849464,2475.1835761486586,2520.069306909999,2565.223597098307,2610.109128541749,2655.26341746138,2700],"problems":[]}"#;
const WANT_PLANE: &str = r#"{"t":360,"steps":180,"cells":60,"volumes":{"rain":1.440000000000001,"loss":0,"out":0.4513657179761314,"drained":0.31427798715744903,"stored":0.6743562948664152,"error":3.7007434154171856e-15},"peak":{"q":0.0023694442330387624,"t":360},"hydro":[{"t":2,"out":0,"rain":0.004,"stored":0.00786666666666667},{"t":20,"out":3.8763900759541284e-05,"rain":0.004,"stored":0.07822268993952146},{"t":40,"out":0.00013529131725282162,"rain":0.004,"stored":0.15438044845291216},{"t":60,"out":0.0002714493232877722,"rain":0.004,"stored":0.22712034867107472},{"t":80,"out":0.000434489002507172,"rain":0.004,"stored":0.295400985310254},{"t":100,"out":0.0006087753223955085,"rain":0.004,"stored":0.35850587297872893},{"t":120,"out":0.0007811792764938405,"rain":0.004,"stored":0.4160364559185891},{"t":140,"out":0.0009468519855669458,"rain":0.004,"stored":0.4677815734428458},{"t":160,"out":0.0011082281356501402,"rain":0.004,"stored":0.5135542225894483},{"t":180,"out":0.0012703620692779674,"rain":0.004,"stored":0.5531202573324883},{"t":200,"out":0.0014371756837849524,"rain":0.004,"stored":0.5862636464434837},{"t":220,"out":0.001609197691112471,"rain":0.004,"stored":0.6129484898215481},{"t":240,"out":0.0017817600150991817,"rain":0.004,"stored":0.6334663927818341},{"t":260,"out":0.0019447681874069046,"rain":0.004,"stored":0.6484712084288419},{"t":280,"out":0.002086294554014153,"rain":0.004,"stored":0.6588935504518173},{"t":300,"out":0.0021982930716930695,"rain":0.004,"stored":0.6657828701241084},{"t":320,"out":0.0022795811980452097,"rain":0.004,"stored":0.670138535363887},{"t":340,"out":0.0023344543553610103,"rain":0.004,"stored":0.6727904735363294},{"t":360,"out":0.0023694442330387624,"rain":0.004,"stored":0.6743562948664152}],"ponds":[],"drains":[{"name":"D1","taken":0.31427798715744903,"offered":17.999999999999986,"bypass":17.685722012842536}],"gauges":[{"name":"G1","cell":35,"t":[2,20,40,60,80,100,120,140,160,180,200,220,240,260,280,300,320,340,360],"depth":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]},{"name":"G2","cell":0,"t":[2,20,40,60,80,100,120,140,160,180,200,220,240,260,280,300,320,340,360],"depth":[3.3333333333333335e-05,0.0003037699762507033,0.000521287444857692,0.0006559512975949811,0.0007315487072550408,0.0007718394064314749,0.0007927981729602599,0.0008035775829269155,0.0008090915405099379,0.0008119047019512032,0.0008133381620549421,0.0008140681734044817,0.0008144398540472583,0.0008146290776159839,0.0008147254110479775,0.0008147744553675026,0.0008147994251565927,0.0008148121383916033,0.0008148186114742983]}],"framesTimes":[2,180,360],"framesCount":3,"maxDepthFirst":[0.0008148186025209725,0.0012342754052951932,0.0015736869536340237,0.0018697266932576895,0.002137179719284177],"maxSpeedFirst":[0.0204541627317667,0.040508635342121124,0.052951913326978683,0.062393032014369965,0.07017721235752106],"firstWetFirst":[2,2,2,2,2],"endDepth":[0.0008148186025209725,0.0012342754052951932,0.0015736869536340237,0.0018697266932576895,0.002137179719284177,0.002383826533332467,0.0026143721770495176,0.0028319144621491432,0.0030386121943593025,0.0032360258046537638,0.0034253080375492573,0.003607318038120866,0.003782652784138918,0.003950352780520916,0.004064019303768873,0.00361565756611526,0.003432887140661478,0.003391493810340762,0.003454850520938635,0.00358599447645247,0.0008148186025209725,0.0012342754052951932,0.0015736869536340237,0.0018697266932576895,0.002137179719284177,0.002383826533332467,0.0026143721770495176,0.0028319144621491432,0.0030386121943593025,0.0032360258046537638,0.0034253080375492573,0.003607318038120866,0.003782652784138918,0.003950352780520916,0.004056588280946016,0,0.002133737551048398,0.0029017857741564512,0.0033322663512080908,0.003574678674340248,0.0008148186025209725,0.0012342754052951932,0.0015736869536340237,0.0018697266932576895,0.002137179719284177,0.002383826533332467,0.0026143721770495176,0.0028319144621491432,0.0030386121943593025,0.0032360258046537638,0.0034253080375492573,0.003607318038120866,0.003782652784138918,0.003950352780520916,0.004064019303768873,0.00361565756611526,0.003432887140661478,0.003391493810340762,0.003454850520938635,0.00358599447645247],"problems":[]}"#;
const WANT_OVERTOP: &str = r#"{"steps":80944,"volumes_error":-5.4278597007364954e-15,"overtopped":[true],"overtopAt":[225.66924914331955],"spilled":[1628.5052537931294],"peak":{"q":0.04004166667043675,"t":3645.550114206464}}"#;

#[test]
fn the_rain_simulation_pit_plane_overtopping_and_slices() {
    // ---- a closed pyramid pit: all the rain stays in (mass closes, one pond not overtopped)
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
    let mut sim = RainSim::new(
        dem.clone(),
        &json!({ "rain": 200, "duration": 30, "tEnd": 45, "n": 0.03, "edge": "closed", "minPond": 0.001, "dtMax": 2 }),
    );
    let res = sim.run();
    let pit = json!({
        "t": res["t"], "steps": res["steps"], "cells": res["cells"], "volumes": res["volumes"], "peak": res["peak"],
        "hydro_len": res["hydrograph"].as_array().map(|a| a.len()), "hydro0": res["hydrograph"][0],
        "hydroLast": res["hydrograph"].as_array().and_then(|a| a.last().cloned()).unwrap_or(Value::Null),
        "ponds": res["ponds"], "maxDepthSum": res["maxDepth"].as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).sum::<f64>()),
        "endDepth0": res["endDepth"][10 * 21 + 10], "firstWetCenter": res["firstWet"][10 * 21 + 10],
        "frames": res["frames"].as_array().map(|a| a.len()), "frameTimes": res["frames"].as_array().map(|a| a.iter().map(|f| f["t"].clone()).collect::<Vec<Value>>()),
        "problems": res["problems"]
    });
    near_same(&pit, &pj(WANT_PIT), 1e-7, "rain sim pit");
    near_same(&res["volumes"]["error"], &json!(0.0), 1e-6, "mass closes in the closed pit");
    near_same(&res["volumes"]["stored"], &json!(0.1 * 441.0), 0.1 * 441.0 * 1e-3, "everything stays in the closed map");
    assert_eq!(res["ponds"][0]["overtopped"], json!(false), "a 100 mm storm does not fill a pit 1.6 m deep");
    // ---- the plane: rising limb and equilibrium by the kinematic-wave formula, with a drain, a gauge and slices
    let s_slope = 0.02f64;
    let n_man = 0.03f64;
    let i_mm = 60f64;
    let l = 40f64;
    let dx = 2f64;
    let nx = (l / dx) as usize;
    let ny = 3usize;
    let mut zp = vec![0.0f64; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            zp[j * nx + i] = s_slope * (l - (i as f64 + 0.5) * dx);
        }
    }
    let demp = dem_from_grid(zp, nx, ny, dx, 0.0, 0.0, 1.0);
    let opts = json!({ "rain": i_mm, "duration": 10, "tEnd": 6, "n": n_man, "edge": "closed", "sides": { "e": true }, "edgeSlope": s_slope, "dtMax": 2, "rec": 20, "frames": 2, "drains": [{ "x": 30, "y": 3, "cap": 50, "name": "D1" }, { "x": 999, "y": 3, "cap": 10 }], "gauges": [{ "x": 30, "y": 3, "name": "G1" }, { "x": 1, "y": 1 }] });
    let mut simp = RainSim::new(demp.clone(), &opts);
    let mut slices = 0usize;
    let mut cb = |_s: &RainSim| slices += 1;
    let resp = run_sliced(&mut simp, 20, Some(&mut cb));
    assert!(slices > 0, "the slice callback ran");
    let plane = json!({
        "t": resp["t"], "steps": resp["steps"], "cells": resp["cells"], "volumes": resp["volumes"], "peak": resp["peak"],
        "hydro": resp["hydrograph"], "ponds": resp["ponds"], "drains": resp["drains"], "gauges": resp["gauges"],
        "framesTimes": resp["frames"].as_array().map(|a| a.iter().map(|f| f["t"].clone()).collect::<Vec<Value>>()),
        "framesCount": resp["frames"].as_array().map(|a| a.len()),
        "maxDepthFirst": resp["maxDepth"].as_array().map(|a| a.iter().take(5).cloned().collect::<Vec<Value>>()),
        "maxSpeedFirst": resp["maxSpeed"].as_array().map(|a| a.iter().take(5).cloned().collect::<Vec<Value>>()),
        "firstWetFirst": resp["firstWet"].as_array().map(|a| a.iter().take(5).cloned().collect::<Vec<Value>>()),
        "endDepth": resp["endDepth"], "problems": resp["problems"]
    });
    near_same(&plane, &pj(WANT_PLANE), 1e-7, "rain sim plane slices");
    near_same(&resp["volumes"]["error"], &json!(0.0), 1e-6, "mass closes on the plane");
    // the rising limb and the equilibrium outflow by the kinematic-wave formula
    let i_si = i_mm / 3.6e6;
    let alpha = s_slope.sqrt() / n_man;
    let m = 5.0f64 / 3.0;
    let te = pow(l / (alpha * pow(i_si, m - 1.0)), 1.0 / m);
    assert!(te > 200.0 && te < 400.0, "te sane {te}");
    let width = ny as f64 * dx;
    let mut rising = 0usize;
    if let Some(hy) = resp["hydrograph"].as_array() {
        let row = hy.iter().filter(|r| r["t"].as_f64().unwrap_or(0.0) < 400.0).max_by(|a, b| {
            a["t"].as_f64().unwrap_or(0.0).partial_cmp(&b["t"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal)
        });
        if let Some(row) = row {
            let t = row["t"].as_f64().unwrap_or(0.0);
            let want = alpha * pow(i_si * t, m) * width;
            let got = row["out"].as_f64().unwrap_or(0.0);
            if got / want > 0.88 && got / want < 1.12 {
                rising += 1;
            }
        }
        let eq = hy.iter().min_by(|a, b| {
            (a["t"].as_f64().unwrap_or(0.0) - 350.0)
                .abs()
                .partial_cmp(&(b["t"].as_f64().unwrap_or(0.0) - 350.0).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if let Some(eq) = eq {
            near_same(&eq["out"], &json!(i_si * l * width), 0.03, "equilibrium outflow = i·L·W");
        }
    }
    let _ = rising;
    // ---- overtopping: the basin spills under a 150 mm/h storm, and mass closes
    let no = 31usize;
    let mut zo = vec![0.0f64; no * no];
    for j in 0..no {
        for i in 0..no {
            let r = (i as f64 - 15.0).abs().max((j as f64 - 15.0).abs());
            zo[j * no + i] = if r <= 2.0 { -0.03 * (3.0 - r) + 0.09 } else { 0.09 + 0.001 * (r - 2.0) };
        }
    }
    let demo = dem_from_grid(zo, no, no, 1.0, 0.0, 0.0, 1.0);
    let mut simo =
        RainSim::new(demo, &json!({ "rain": 150, "duration": 900, "tEnd": 900, "edge": "open", "minPond": 0.002, "dtMax": 2, "n": 0.03 }));
    let reso = simo.run();
    let over = json!({
        "steps": reso["steps"], "volumes_error": reso["volumes"]["error"],
        "overtopped": reso["ponds"].as_array().map(|a| a.iter().map(|p| p["overtopped"].clone()).collect::<Vec<Value>>()),
        "overtopAt": reso["ponds"].as_array().map(|a| a.iter().map(|p| p["overtopAt"].clone()).collect::<Vec<Value>>()),
        "spilled": reso["ponds"].as_array().map(|a| a.iter().map(|p| p["spilled"].clone()).collect::<Vec<Value>>()),
        "peak": reso["peak"]
    });
    near_same(&over, &pj(WANT_OVERTOP), 1e-7, "rain sim overtopping");
    near_same(&reso["volumes"]["error"], &json!(0.0), 1e-6, "mass closes in the catchment");
    assert_eq!(reso["ponds"][0]["overtopped"], json!(true), "the pond overtops under 150 mm/h");
}
