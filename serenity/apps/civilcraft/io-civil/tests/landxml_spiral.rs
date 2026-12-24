//! landxml.js's 0.16.0 spiral writing/reading, `<Cant>`, PlanFeatures and profile `CircCurve` against the values
//! the JS module returns under `node` (oracle scripts kept out of the repo).

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::featureline::read_feature;
use cc_civil::profile::{Pvi, build_profile};
use cc_civil::rail::{cant_plan, clean_rail};
use cc_io_civil::landxml::{WAlignment, WCant, cant_xml, read_land_xml, write_land_xml};
use serde_json::{Value, json};

const XML: &str = include_str!("fixtures/landxml_geom/spiral_cant_features.xml");
const CANT: &str = include_str!("fixtures/landxml_geom/cant_spiral.xml");

fn close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() <= eps, "{a} != {b}");
}

fn spiral_al() -> cc_civil::alignment::Alignment {
    build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, ..Default::default() },
            Pi { x: 500.0, y: 0.0, r: 200.0, ls1: 60.0, ls2: 40.0, cant: 80.0, ..Default::default() },
            Pi { x: 900.0, y: 300.0, ..Default::default() },
        ],
        100.0,
    )
}
fn rail() -> Value {
    clean_rail(Some(&json!({ "on": true, "gauge": 1435, "pivot": "low" })), "m")
}

#[test]
fn writer_prints_spirals_cant_circle_profile_and_plan_features_as_the_node_oracle() {
    let al = spiral_al();
    let r = rail();
    let plan = cant_plan(&al, &r, Some(80.0), Some(30.0), "m", "a1", "A");
    let prof = build_profile(&[
        Pvi { sta: 0.0, z: 10.0, l: Some(0.0), k: None, r: 0.0 },
        Pvi { sta: 100.0, z: 12.0, l: Some(0.0), k: None, r: 500.0 },
        Pvi { sta: 200.0, z: 10.0, l: Some(0.0), k: None, r: 0.0 },
    ]);
    let feature = read_feature(&json!({
        "name": "F",
        "pts": [{ "x": 1, "y": 2, "z": 3, "b": 0.2 }, { "x": 10, "y": 2, "z": 3 }, { "x": 10, "y": 12, "z": 5 }],
        "closed": false,
        "use": "eg"
    }));
    let xml = write_land_xml(
        "P",
        "m",
        &[],
        &[],
        &[WAlignment {
            name: "A".into(),
            alignment: Some(&al),
            eg: None,
            profile: Some(("FG".into(), &prof)),
            cant: Some(WCant { plan, rail: r, speed: Some(80.0) }),
        }],
        &[],
        &[feature],
        1_767_323_045_000.0, // 2026-01-02T03:04:05Z on the wall clock as the oracle's new Date(2026, 0, 2, 3, 4, 5)
        None,
    );
    assert_eq!(xml, XML, "the written XML differs from the 0.16.0 JS writer");
}

#[test]
fn reader_returns_spiral_pis_cant_circle_profile_and_features_as_the_node_oracle() {
    let v = read_land_xml(XML).expect("read");
    let notes: Vec<&str> = v["notes"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    // the arc's 2D <Center> is a 2D point: the two-dimensional feature point note
    assert_eq!(notes, vec![cc_civil::i18n::t("lx.fl.noz", &[("name", cc_civil::i18n::F::S("F".into()))])]);
    let a = &v["alignments"][0];
    assert_eq!(a["name"], "A");
    close(a["start"].as_f64().unwrap_or(f64::NAN), 100.0, 0.0);
    let pis = a["pis"].as_array().expect("pis");
    assert_eq!(pis.len(), 3);
    assert!(pis[0].get("ls1").is_none());
    close(pis[0]["x"].as_f64().unwrap_or(f64::NAN), 0.0, 0.0);
    close(pis[1]["x"].as_f64().unwrap_or(f64::NAN), 499.999_999_999_990_8, 1e-9);
    close(pis[1]["y"].as_f64().unwrap_or(f64::NAN), 0.0, 1e-9);
    close(pis[1]["r"].as_f64().unwrap_or(f64::NAN), 200.0, 0.0);
    close(pis[1]["ls1"].as_f64().unwrap_or(f64::NAN), 60.0, 0.0);
    close(pis[1]["ls2"].as_f64().unwrap_or(f64::NAN), 40.0, 0.0);
    close(pis[1]["cant"].as_f64().unwrap_or(f64::NAN), 80.0, 0.0);
    assert!(pis[1].get("tr").is_none());
    // <Cant> on the alignment record
    assert_eq!(a["cant"]["gauge"].as_f64(), Some(1435.0));
    assert_eq!(a["cant"]["pivot"], "low");
    close(a["cant"]["speed"].as_f64().unwrap_or(f64::NAN), 80.0, 0.0);
    assert_eq!(a["cant"]["speedUnit"], "km/h");
    // CircCurve: the PVI carries R
    let pv = &a["profiles"][0]["pvis"];
    assert_eq!(pv[0].as_object().map(|o| o.contains_key("R")), Some(false));
    close(pv[1]["R"].as_f64().unwrap_or(f64::NAN), 500.0, 0.0);
    close(pv[1]["sta"].as_f64().unwrap_or(f64::NAN), 100.0, 0.0);
    // PlanFeatures
    let f = &v["features"][0];
    assert_eq!(f["name"], "F");
    assert_eq!(f["closed"], false);
    assert_eq!(f["use"], "eg");
    let pts = f["pts"].as_array().expect("pts");
    assert_eq!(pts.len(), 3);
    close(pts[0]["x"].as_f64().unwrap_or(f64::NAN), 1.0, 0.0);
    close(pts[0]["y"].as_f64().unwrap_or(f64::NAN), 2.0, 0.0);
    close(pts[0]["z"].as_f64().unwrap_or(f64::NAN), 3.0, 0.0);
    close(pts[0]["b"].as_f64().unwrap_or(f64::NAN), 0.199_999_999_999_999_9, 1e-12);
    close(pts[1]["x"].as_f64().unwrap_or(f64::NAN), 10.0, 0.0);
    close(pts[2]["z"].as_f64().unwrap_or(f64::NAN), 5.0, 0.0);
    assert!(pts[1].get("b").is_none());
}

#[test]
fn writer_and_reader_round_trip_the_spiral_alignment_quietly() {
    let al = spiral_al();
    let r = rail();
    let plan = cant_plan(&al, &r, Some(80.0), Some(30.0), "m", "a1", "A");
    let xml = write_land_xml(
        "P",
        "m",
        &[],
        &[],
        &[WAlignment {
            name: "A".into(),
            alignment: Some(&al),
            eg: None,
            profile: None,
            cant: Some(WCant { plan, rail: r, speed: Some(80.0) }),
        }],
        &[],
        &[],
        1_767_323_045_000.0,
        None,
    );
    let v = read_land_xml(&xml).expect("read back");
    let notes: Vec<&str> = v["notes"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert!(notes.is_empty(), "{notes:?}");
    let pis = v["alignments"][0]["pis"].as_array().expect("pis");
    assert_eq!(pis.len(), 3);
    close(pis[1]["x"].as_f64().unwrap_or(f64::NAN), 500.0, 1e-8);
    close(pis[1]["y"].as_f64().unwrap_or(f64::NAN), 0.0, 1e-8);
    close(pis[1]["r"].as_f64().unwrap_or(f64::NAN), 200.0, 1e-8);
    close(pis[1]["ls1"].as_f64().unwrap_or(f64::NAN), 60.0, 1e-8);
    close(pis[1]["ls2"].as_f64().unwrap_or(f64::NAN), 40.0, 1e-8);
    close(pis[1]["cant"].as_f64().unwrap_or(f64::NAN), 80.0, 1e-8);
}

#[test]
fn cant_xml_matches_the_node_oracle() {
    let al = spiral_al();
    let r = rail();
    let plan = cant_plan(&al, &r, Some(80.0), Some(30.0), "m", "a1", "A");
    let got = cant_xml("A", &plan, &r, "m", Some(80.0), None, Some(&al));
    assert_eq!(got, CANT);
}

#[test]
fn compound_alignment_writes_the_two_cs_spirals_the_node_oracle_prints() {
    let al = build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, ..Default::default() },
            Pi { x: 600.0, y: 0.0, r: 200.0, ls1: 30.0, lsc: 20.0, ..Default::default() },
            Pi { x: 900.0, y: 300.0, r: 200.0, ls2: 30.0, lsc: 20.0, ..Default::default() },
            Pi { x: 1400.0, y: 600.0, ..Default::default() },
        ],
        0.0,
    );
    assert!(al.ok(), "{:?}", al.errors);
    let xml = write_land_xml(
        "P",
        "m",
        &[],
        &[],
        &[WAlignment { name: "C".into(), alignment: Some(&al), eg: None, profile: None, cant: None }],
        &[],
        &[],
        1_767_323_045_000.0,
        None,
    );
    // csSpirals: a reverse spiral (k1 > 0 > k2) is cut where the curvature is zero into two Spiral elements
    let first = "<Spiral rot=\"ccw\" spiType=\"clothoid\" length=\"10\" radiusStart=\"200\" radiusEnd=\"INF\" staStart=\"751.1827439214\" theta=\"1.43239449\" totalX=\"9.9983333995\" totalY=\"0.1666547622\" tanLong=\"6.6668849337\" tanShort=\"3.3335317588\" constant=\"44.72135955\"><Start>122.0053957153 701.4305028656</Start><PI>125.0736742352 702.7336148759</PI><End>131.273296447 705.1855608684</End></Spiral>";
    let second = "<Spiral rot=\"cw\" spiType=\"clothoid\" length=\"10\" radiusStart=\"INF\" radiusEnd=\"200\" staStart=\"761.1827439214\" theta=\"1.43239449\" totalX=\"9.9993750181\" totalY=\"0.0833296132\" tanLong=\"6.6668849337\" tanShort=\"3.3335317588\" constant=\"44.72135955\"><Start>131.273296447 705.1855608684</Start><PI>137.4729186588 707.6375068609</PI><End>140.5411971787 708.9406188712</End></Spiral>";
    assert!(xml.contains(first), "{xml}");
    assert!(xml.contains(second), "{xml}");
    assert_eq!(xml.matches("<Spiral ").count(), 4);
}
