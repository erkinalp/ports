//! landxml.js's coordinate-geometry reading (0.14 `coordGeom*` / `fitRoundedCoordGeom` / `readCoordGeom`) against the
//! values the 0.16.0 JS module returns under `node` for the same LandXML text (oracle scripts kept out of the repo).

use serde_json::Value;

const ROUNDED: &str = include_str!("fixtures/landxml_geom/rounded_decimetre.xml");
const STANDALONE: &str = include_str!("fixtures/landxml_geom/standalone_rounded.xml");

const NOTE_ROUNDED: &str = "Alignment \"A\" was adjusted for independently rounded source values and kept its supplied endpoints and starting station. Check the imported geometry and measured stations before use.";
const NOTE_ADJUSTED: &str = "Alignment \"A\" was adjusted within the file's coordinate precision and kept its supplied endpoints. Check the imported joins and measured stations before use.";
const NOTE_GAP: &str = "Alignment \"A\" was not imported: its element 2 starts 0.050 m away from where the element before it ends (east, north 300.000, 100.000). The file's own geometry does not join; fix it in the source file.";
const NOTE_JOINFIT: &str = "Alignment \"A\" was skipped because a straight-line join could not be reconciled within the file's coordinate and measurement precision. Check the source joins, lengths and stations, then export again.";
const NOTE_PRECISION: &str = "Alignment \"A\" was skipped because its geometry or measured stations conflict beyond the file's coordinate precision. Check the source coordinates, lengths, stations, curve radii, sweep angles and angular units, then export again.";

fn read(xml: &str) -> Value {
    match cc_io_civil::landxml::read_land_xml(xml) {
        Ok(v) => v,
        Err(e) => panic!("read failed: {e}"),
    }
}
fn notes(v: &Value) -> Vec<String> {
    v["notes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
fn al(v: &Value) -> &Value {
    &v["alignments"][0]
}
fn close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() <= eps, "{a} != {b}");
}
fn pis(v: &Value) -> Vec<(f64, f64, f64)> {
    al(v)["pis"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| (p["x"].as_f64().unwrap_or(f64::NAN), p["y"].as_f64().unwrap_or(f64::NAN), p["r"].as_f64().unwrap_or(f64::NAN)))
                .collect()
        })
        .unwrap_or_default()
}
fn doc(al_attrs: &str, els: &[&str]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\" version=\"1.2\">\n  <Units><Metric linearUnit=\"meter\" angularUnit=\"decimal degrees\"/></Units>\n  <Project name=\"P\"/>\n  <Alignments name=\"A\"><Alignment {al_attrs}><CoordGeom>\n{}\n      </CoordGeom></Alignment></Alignments></LandXML>\n",
        els.iter().map(|e| format!("        {e}")).collect::<Vec<_>>().join("\n")
    )
}
fn line(sta: &str, len: &str, s: &str, e: &str) -> String {
    format!("<Line staStart=\"{sta}\" length=\"{len}\"><Start>{s}</Start><End>{e}</End></Line>")
}

#[test]
fn rounded_source_fit_adjusts_the_pi() {
    // `landxml.js` readLandXml: "lx.al.rounded"; the decimetre rounding is fitted in the source cells.
    let v = read(ROUNDED);
    assert_eq!(notes(&v), vec![NOTE_ROUNDED.to_string()]);
    assert_eq!(al(&v)["start"].as_f64(), Some(998.0));
    let p = pis(&v);
    assert_eq!(p.len(), 4);
    for (got, want) in p.iter().zip([
        (3115000.4, 10070078.0, 0.0),
        (3114340.3, 10070204.2, 0.0),
        (3113668.644202886, 10070225.149574436, 1201.3046784096416),
        (3113009.5, 10070356.0, 0.0),
    ]) {
        close(got.0, want.0, 1e-9);
        close(got.1, want.1, 1e-9);
        close(got.2, want.2, 1e-9);
    }
}

#[test]
fn standalone_arc_with_rounded_zero_lines() {
    // A lone arc flanked by print-zero straight lines: "lx.al.adjusted" with the arc PI refined in the chord frame.
    let v = read(STANDALONE);
    assert_eq!(notes(&v), vec![NOTE_ADJUSTED.to_string()]);
    let p = pis(&v);
    assert_eq!(p.len(), 3);
    for (got, want) in
        p.iter().zip([(10337.46, 21315.63, 0.0), (10070.040187888275, 20001.167492756682, 2537.48), (11005.63, 19039.92, 0.0)])
    {
        close(got.0, want.0, 1e-9);
        close(got.1, want.1, 1e-9);
        close(got.2, want.2, 1e-9);
    }
}

#[test]
fn straight_line_join_is_repaired_within_rounding() {
    let xml = doc(
        "name=\"A\" length=\"211.80\" staStart=\"0.00\"",
        &[&line("0.00", "100.00", "100.00 200.00", "100.00 300.00"), &line("100.00", "111.80", "100.00 300.01", "150.00 400.00")],
    );
    let v = read(&xml);
    assert_eq!(notes(&v), vec![NOTE_ADJUSTED.to_string()]);
    // The printed anchor stays (fitRoundedCoordGeom's shared-line branch returns the bounded snap and printed anchors).
    let p = pis(&v);
    assert_eq!(p, vec![(200.0, 100.0, 0.0), (300.0, 100.0, 0.0), (400.0, 150.0, 0.0)]);
}

#[test]
fn gaps_and_unreconcilable_line_joins_are_named() {
    let gap = doc(
        "name=\"A\" length=\"211.80\" staStart=\"0.00\"",
        &[&line("0.00", "100.00", "100.00 200.00", "100.00 300.00"), &line("100.00", "111.80", "100.00 300.05", "150.00 400.00")],
    );
    let v = read(&gap);
    assert_eq!(notes(&v), vec![NOTE_GAP.to_string()]);
    assert_eq!(v["alignments"].as_array().map(Vec::len), Some(0));

    let join = doc(
        "name=\"A\" length=\"211.80\" staStart=\"0.00\"",
        &[&line("0.00", "100.00", "100.00 200.00", "100.00 300.00"), &line("100.00", "111.80", "100.00 300.001", "150.00 400.00")],
    );
    let v = read(&join);
    assert_eq!(notes(&v), vec![NOTE_JOINFIT.to_string()]);
    assert_eq!(v["alignments"].as_array().map(Vec::len), Some(0));
}

#[test]
fn conflicts_beyond_the_printed_precision_skip_the_alignment() {
    // Declared total shorter than the outer chord.
    let short_total = doc("name=\"A\" length=\"50.00\" staStart=\"0.00\"", &[&line("0.00", "100.00", "100.00 200.00", "100.00 300.00")]);
    assert_eq!(notes(&read(&short_total)), vec![NOTE_PRECISION.to_string()]);
    // A malformed measurement attribute.
    let bad_attr = doc("name=\"A\" length=\"abc\" staStart=\"0\"", &[&line("0", "100", "100 200", "100 300")]);
    assert_eq!(notes(&read(&bad_attr)), vec![NOTE_PRECISION.to_string()]);
    // A negative radius.
    let bad_radius = doc(
        "name=\"A\" length=\"100\" staStart=\"0\"",
        &[
            "<Curve rot=\"ccw\" crvType=\"arc\" radius=\"-5\" length=\"80\" staStart=\"0\" delta=\"90\"><Start>0 0</Start><Center>0 50</Center><End>50 50</End></Curve>",
        ],
    );
    assert_eq!(notes(&read(&bad_radius)), vec![NOTE_PRECISION.to_string()]);
    // A length declaration that cannot hold with the printed coordinates.
    let conflict = doc("name=\"A\" length=\"100.50\" staStart=\"0.00\"", &[&line("0.00", "100.50", "100.00 200.00", "100.00 300.00")]);
    assert_eq!(notes(&read(&conflict)), vec![NOTE_PRECISION.to_string()]);
}

#[test]
fn arc_sweep_uses_the_files_angular_unit() {
    // 90 degrees written as 100 grads; delta = 100 with angularUnit="grads" is accepted, not with degrees or radians.
    let els = [
        "<Line staStart=\"0\" length=\"50\"><Start>0 0</Start><End>0 50</End></Line>",
        "<Curve rot=\"ccw\" crvType=\"arc\" radius=\"100\" length=\"157.0796326795\" staStart=\"50\" chord=\"141.4213562373\" delta=\"100\" tangent=\"100\" external=\"41.4213562373\" midOrd=\"29.2893218813\"><Start>0 50</Start><Center>100 50</Center><End>100 150</End><PI>0 150</PI></Curve>",
    ];
    let make = |unit: &str| {
        let mut x = doc("name=\"A\" length=\"207.0796326795\" staStart=\"0\"", &els);
        x = x.replace(
            "<Metric linearUnit=\"meter\" angularUnit=\"decimal degrees\"/>",
            &format!("<Metric linearUnit=\"meter\" angularUnit=\"{unit}\"/>"),
        );
        x
    };
    let v = read(&make("grads"));
    assert!(notes(&v).is_empty(), "{:?}", notes(&v));
    let p = pis(&v);
    assert_eq!(p.len(), 3);
    for (got, want) in p.iter().zip([(0.0, 0.0, 0.0), (150.0, 0.0, 100.0), (150.0, 100.0, 0.0)]) {
        close(got.0, want.0, 1e-9);
        close(got.1, want.1, 1e-9);
        close(got.2, want.2, 1e-9);
    }
    assert_eq!(notes(&read(&make("decimal degrees"))), vec![NOTE_PRECISION.to_string()]);
    assert_eq!(notes(&read(&make("radians"))), vec![NOTE_PRECISION.to_string()]);
}

#[test]
fn a_lone_spiral_is_unreadable_and_an_unknown_spiral_type_is_named_and_skipped() {
    // A lone Spiral (no Curve, no Spiral on both sides) is not a recorded shape: `lx.al.unread`, as in the JS.
    let spiral = doc(
        "name=\"A\" length=\"200\" staStart=\"0\"",
        &[
            "<Spiral rot=\"ccw\" spiType=\"clothoid\" length=\"50\" radiusStart=\"INF\" radiusEnd=\"300\" staStart=\"0\"><Start>0 0</Start><PI>50 0</PI><End>10 10</End></Spiral>",
        ],
    );
    assert_eq!(notes(&read(&spiral)), vec!["Alignment \"A\" could not be read.".to_string()]);
    let odd = doc(
        "name=\"A\" length=\"200\" staStart=\"0\"",
        &[
            "<Spiral rot=\"ccw\" spiType=\"parabola\" length=\"50\" radiusStart=\"INF\" radiusEnd=\"300\" staStart=\"0\"><Start>0 0</Start><PI>50 0</PI><End>100 10</End></Spiral>",
        ],
    );
    assert_eq!(
        notes(&read(&odd)),
        vec!["Alignment \"A\" uses a parabola spiral. Only clothoid spirals are read, so it was skipped.".to_string()]
    );
}

#[test]
fn writer_prints_alignment_to_ten_decimals_and_reads_back_quietly() {
    use cc_civil::alignment::{Pi, build_alignment};
    let model_pis = [
        Pi { x: 0.0, y: 0.0, ..Default::default() },
        Pi { x: 150.0, y: 0.0, r: 100.0, ..Default::default() },
        Pi { x: 150.0, y: 100.0, ..Default::default() },
    ];
    let model = build_alignment(&model_pis, 10.0);
    assert!(model.ok());
    let xml = cc_io_civil::landxml::write_land_xml(
        "P",
        "m",
        &[],
        &[],
        &[cc_io_civil::landxml::WAlignment { name: "A".into(), alignment: Some(&model), eg: None, profile: None, cant: None }],
        &[],
        &[],
        0.0,
        None,
    );
    // alignmentNum: ten printed decimals (the JS writer's ALIGNMENT_DECIMALS).
    assert!(xml.contains("length=\"207.0796326795\" staStart=\"10\""), "{xml}");
    assert!(xml.contains("<Start>0 0</Start><End>0 50</End>"), "{xml}");
    assert!(xml.contains("radius=\"100\" length=\"157.0796326795\""), "{xml}");
    let v = read(&xml);
    assert!(notes(&v).is_empty(), "{:?}", notes(&v));
    let p = pis(&v);
    assert_eq!(p.len(), 3);
    close(p[1].0, 150.0, 1e-9);
    close(p[1].1, 0.0, 1e-9);
    close(p[1].2, 100.0, 1e-9);
    assert_eq!(al(&v)["start"].as_f64(), Some(10.0));
}
