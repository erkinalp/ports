//! collada-write.js — cc-collada: the Collada 1.4.1 writer every app shares (0.9 SU.1125, session bim-dae-09): XML
//! escaping, numbers (12 significant digits), NCName names, matrices, geometry/instance/node/effect/material text,
//! the geolocation root extra, the whole document (Z up, metres) and Google Earth's doc.kml. DOM-free, no dependency
//! (the JavaScript 0.14.0 `app/collada-write.js`; the date is passed in — there is no clock in the engine).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use crate::js::{self, num_str, tidy};

/// `xmlText`: control and non-character code points removed, then `& < > "` escaped.
pub fn xml_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let u = c as u32;
        if u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0xfffe || u == 0xffff {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `fx(x)`: `Number(x.toPrecision(12))` shown as JS writes a number, tiny values and −0 as 0.
pub fn fx(x: f64) -> String {
    let mut v = if x.is_finite() { tidy(x) } else { x };
    if v == 0.0 || v.abs() < 1e-12 {
        v = 0.0;
    }
    num_str(v)
}

/// `ncName(s)`: Collada 1.4.1 `name` attributes are NCNames (no spaces or punctuation, no leading digit).
pub fn nc_name(s: &str) -> String {
    let mut t = String::new();
    let mut in_run = false;
    for c in s.chars() {
        if c.is_alphabetic() || c.is_numeric() || c == '.' || c == '_' || c == '-' {
            t.push(c);
            in_run = false;
        } else if !in_run {
            t.push('_');
            in_run = true;
        }
    }
    let first_ok = t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    if first_ok { t } else { format!("_{t}") }
}

/// `nameExtra(s, more)`: the exact name in a node's `<extra>` for ModelCraft's reader.
pub fn name_extra(s: &str, more: &str) -> String {
    format!("<extra><technique profile=\"ModelCraft\"><name>{}</name></technique>{more}</extra>", xml_text(s))
}

/// `rowMajor(m)`: a column-major 4×4 matrix as Collada's row-major text.
pub fn row_major(m: &[f64; 16]) -> String {
    let mut rows: Vec<String> = Vec::new();
    for r in 0..4 {
        let mut cells: Vec<String> = Vec::new();
        for c in 0..4 {
            cells.push(fx(m[c * 4 + r]));
        }
        rows.push(cells.join(" "));
    }
    rows.join(" ")
}

/// A float `<source>` of xyz triples with its accessor.
pub fn source_xml(sid: &str, arr: &[f64], num: Option<&dyn Fn(f64) -> String>) -> String {
    let fmt = |v: f64| match num {
        Some(f) => f(v),
        None => fx(v),
    };
    let vals: Vec<String> = arr.iter().map(|v| fmt(*v)).collect();
    let n = arr.len();
    format!(
        "<source id=\"{sid}\"><float_array id=\"{sid}-array\" count=\"{n}\">{}</float_array><technique_common><accessor source=\"#{sid}-array\" count=\"{}\" stride=\"3\"><param name=\"X\" type=\"float\"/><param name=\"Y\" type=\"float\"/><param name=\"Z\" type=\"float\"/></accessor></technique_common></source>",
        vals.join(" "),
        num_str((n / 3) as f64)
    )
}

/// One primitive set of `geometryXml`: a `<polylist>` with `vcount` or `<triangles>` without it.
pub struct GeomSet<'a> {
    pub material: Option<&'a str>,
    pub vcount: Option<&'a [f64]>,
    pub p: &'a [f64],
}

fn join_nums(arr: &[f64]) -> String {
    arr.iter().map(|x| num_str(*x)).collect::<Vec<_>>().join(" ")
}

/// `geometryXml`: one `<geometry>` — positions, normals, a primitive per set, loose lines.
#[allow(clippy::too_many_arguments)]
pub fn geometry_xml(
    id: &str,
    name: &str,
    pos: &[f64],
    nrm: &[f64],
    sets: &[GeomSet],
    lines: &[f64],
    num: Option<&dyn Fn(f64) -> String>,
) -> String {
    let mut parts: Vec<String> = vec![source_xml(&format!("{id}-pos"), pos, num)];
    if !nrm.is_empty() {
        parts.push(source_xml(&format!("{id}-nrm"), nrm, num));
    }
    parts.push(format!("<vertices id=\"{id}-vtx\"><input semantic=\"POSITION\" source=\"#{id}-pos\"/></vertices>"));
    let inputs = format!(
        "<input semantic=\"VERTEX\" source=\"#{id}-vtx\" offset=\"0\"/><input semantic=\"NORMAL\" source=\"#{id}-nrm\" offset=\"1\"/>"
    );
    for set in sets {
        let mat = match set.material {
            Some(m) if !m.is_empty() => format!(" material=\"{m}\""),
            _ => String::new(),
        };
        match set.vcount {
            Some(vc) => parts.push(format!(
                "<polylist count=\"{}\"{mat}>{inputs}<vcount>{}</vcount><p>{}</p></polylist>",
                num_str(vc.len() as f64),
                join_nums(vc),
                join_nums(set.p)
            )),
            None => parts.push(format!(
                "<triangles count=\"{}\"{mat}>{inputs}<p>{}</p></triangles>",
                num_str((set.p.len() / 6) as f64),
                join_nums(set.p)
            )),
        }
    }
    if !lines.is_empty() {
        parts.push(format!(
            "<lines count=\"{}\"><input semantic=\"VERTEX\" source=\"#{id}-vtx\" offset=\"0\"/><p>{}</p></lines>",
            num_str((lines.len() / 2) as f64),
            join_nums(lines)
        ));
    }
    format!("<geometry id=\"{id}\" name=\"{}\"><mesh>{}</mesh></geometry>", xml_text(&nc_name(name)), parts.join(""))
}

/// `instanceGeometryXml`: `<instance_geometry>` binding each material symbol to the material of the same id.
pub fn instance_geometry_xml(gid: &str, materials: &[String]) -> String {
    let bind = if materials.is_empty() {
        String::new()
    } else {
        format!(
            "<bind_material><technique_common>{}</technique_common></bind_material>",
            materials.iter().map(|m| format!("<instance_material symbol=\"{m}\" target=\"#{m}\"/>")).collect::<Vec<_>>().join("")
        )
    };
    format!("<instance_geometry url=\"#{gid}\">{bind}</instance_geometry>")
}

/// `nodeXml`: a `<node>` — its matrix (column-major), then its content, then its `<extra>`.
pub fn node_xml(id: &str, name: &str, matrix: Option<&[f64; 16]>, body: &str, extra: &str) -> String {
    let mat = match matrix {
        Some(m) => format!("<matrix sid=\"transform\">{}</matrix>", row_major(m)),
        None => String::new(),
    };
    format!("<node id=\"{id}\" name=\"{}\" type=\"NODE\">{mat}{body}{extra}</node>", xml_text(&nc_name(name)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub id: String,
    pub rgb: [f64; 3],
    pub alpha: Option<f64>,
}

/// `<library_effects>`: one lambert per entry, diffuse = rgb; alpha < 1 adds transparent / transparency (A_ONE).
pub fn effects_xml(effects: &[Effect]) -> String {
    let body: String = effects
        .iter()
        .map(|e| {
            let a = e.alpha.unwrap_or(1.0);
            let see = if a < 1.0 {
                format!(
                    "<transparent opaque=\"A_ONE\"><color>1 1 1 {}</color></transparent><transparency><float>1</float></transparency>",
                    fx(a)
                )
            } else {
                String::new()
            };
            format!(
                "<effect id=\"{}\"><profile_COMMON><technique sid=\"common\"><lambert><diffuse><color sid=\"diffuse\">{} 1</color></diffuse>{see}</lambert></technique></profile_COMMON></effect>",
                e.id,
                e.rgb.iter().map(|x| fx(*x)).collect::<Vec<_>>().join(" ")
            )
        })
        .collect();
    format!("<library_effects>{body}</library_effects>")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub id: String,
    pub name: String,
    pub effect: String,
}

/// `<library_materials>`: `{ id, name, effect }` each.
pub fn materials_xml(materials: &[Material]) -> String {
    let body: String = materials
        .iter()
        .map(|m| format!("<material id=\"{}\" name=\"{}\"><instance_effect url=\"#{}\"/></material>", m.id, xml_text(&m.name), m.effect))
        .collect();
    format!("<library_materials>{body}</library_materials>")
}

const ALT_MODES: [&str; 3] = ["relativeToGround", "absolute", "clampToGround"];

#[derive(Debug, Clone, Default)]
pub struct Geo {
    pub lon: f64,
    pub lat: f64,
    pub alt: Option<f64>,
    pub altitude_mode: Option<String>,
    pub heading: Option<f64>,
    pub crs: Option<String>,
}

fn non_nan(v: Option<f64>) -> f64 {
    match v {
        Some(x) if !x.is_nan() && x.is_finite() => x,
        _ => 0.0,
    }
}

/// `geoExtraXml`: where the model's origin is on the earth (WGS 84), for the root `<extra>`.
pub fn geo_extra_xml(geo: Option<&Geo>) -> String {
    let Some(g) = geo else { return String::new() };
    if !g.lon.is_finite() || !g.lat.is_finite() {
        return String::new();
    }
    let mode = match g.altitude_mode.as_deref() {
        Some(m) if ALT_MODES.contains(&m) => m,
        _ => "relativeToGround",
    };
    let crs = match g.crs.as_deref() {
        Some(c) if !c.is_empty() => format!("<crs>{}</crs>", xml_text(c)),
        _ => String::new(),
    };
    format!(
        "<extra><technique profile=\"CadCraft\"><geographic_location><longitude>{}</longitude><latitude>{}</latitude><altitude mode=\"{mode}\">{}</altitude><heading>{}</heading>{crs}</geographic_location></technique></extra>",
        fx(g.lon),
        fx(g.lat),
        fx(non_nan(g.alt)),
        fx(non_nan(g.heading))
    )
}

#[derive(Debug, Clone, Default)]
pub struct Document {
    pub tool: String,
    /// the ISO timestamp (`toISOString()`), passed in: no clock in the engine
    pub date: String,
    pub effects: Vec<Effect>,
    pub materials: Vec<Material>,
    pub geometries: Vec<String>,
    pub library_nodes: Vec<String>,
    pub scene: String,
    pub extra: String,
}

fn iso_of(date: &str) -> String {
    // Date.prototype.toISOString().replace(/\.\d+Z$/, 'Z')
    if let Some(body) = date.strip_suffix('Z') {
        if let Some(dot) = body.rfind('.') {
            let frac = &body[dot + 1..];
            if !frac.is_empty() && frac.chars().all(|c| c.is_ascii_digit()) {
                return format!("{}Z", &body[..dot]);
            }
        }
    }
    date.to_string()
}

fn wrap(out: &mut Vec<String>, open: &str, list: &[String], close: &str) {
    for (i, x) in list.iter().enumerate() {
        let mut s = String::new();
        if i == 0 {
            s.push_str(open);
        }
        s.push_str(x);
        if i == list.len() - 1 {
            s.push_str(close);
        }
        out.push(s);
    }
}

/// `documentParts`: the document text as pieces, joined by '\n' (one per geometry and library node).
pub fn document_parts(o: &Document) -> Vec<String> {
    let iso = iso_of(&o.date);
    let mut out: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>".into(),
        "<COLLADA xmlns=\"http://www.collada.org/2005/11/COLLADASchema\" version=\"1.4.1\">".into(),
        format!(
            "<asset><contributor><authoring_tool>{}</authoring_tool></contributor><created>{iso}</created><modified>{iso}</modified><unit name=\"meter\" meter=\"1\"/><up_axis>Z_UP</up_axis></asset>",
            xml_text(&o.tool)
        ),
    ];
    if !o.effects.is_empty() {
        out.push(effects_xml(&o.effects));
        out.push(materials_xml(&o.materials));
    }
    if !o.geometries.is_empty() {
        wrap(&mut out, "<library_geometries>", &o.geometries, "</library_geometries>");
    }
    if !o.library_nodes.is_empty() {
        wrap(&mut out, "<library_nodes>", &o.library_nodes, "</library_nodes>");
    }
    out.push(format!("<library_visual_scenes>{}</library_visual_scenes>", o.scene));
    out.push("<scene><instance_visual_scene url=\"#scene\"/></scene>".into());
    if !o.extra.is_empty() {
        out.push(o.extra.clone());
    }
    out.push("</COLLADA>".into());
    out.push(String::new());
    out
}

/// `documentXml`: the whole file (Collada 1.4.1, Z up, metres).
pub fn document_xml(o: &Document) -> String {
    document_parts(o).join("\n")
}

#[derive(Debug, Clone, Default)]
pub struct Kml {
    pub name: String,
    pub href: String,
    pub lon: f64,
    pub lat: f64,
    pub alt: Option<f64>,
    pub altitude_mode: Option<String>,
    pub heading: Option<f64>,
}

/// `kmlModel`: Google Earth's doc.kml for a .kmz holding the model at `href` (KML 2.2).
pub fn kml_model(k: &Kml) -> String {
    let mode = match k.altitude_mode.as_deref() {
        Some(m) if ALT_MODES.contains(&m) => m,
        _ => "relativeToGround",
    };
    let heading = non_nan(k.heading);
    let h = heading % 360.0;
    let h = (h + 360.0) % 360.0;
    let alt = non_nan(k.alt);
    [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string(),
        "<kml xmlns=\"http://www.opengis.net/kml/2.2\">".to_string(),
        format!("<Placemark><name>{}</name>", xml_text(&k.name)),
        format!(
            "<LookAt><longitude>{}</longitude><latitude>{}</latitude><altitude>0</altitude><heading>{}</heading><tilt>60</tilt><range>150</range><altitudeMode>relativeToGround</altitudeMode></LookAt>",
            fx(k.lon),
            fx(k.lat),
            fx(h)
        ),
        format!(
            "<Model><altitudeMode>{mode}</altitudeMode><Location><longitude>{}</longitude><latitude>{}</latitude><altitude>{}</altitude></Location>",
            fx(k.lon),
            fx(k.lat),
            fx(alt)
        ),
        format!("<Orientation><heading>{}</heading><tilt>0</tilt><roll>0</roll></Orientation><Scale><x>1</x><y>1</y><z>1</z></Scale>", fx(h)),
        format!("<Link><href>{}</href></Link></Model></Placemark>", xml_text(&k.href)),
        "</kml>".to_string(),
        String::new(),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as J, json};

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn strs(a: &[String]) -> J {
        J::Array(a.iter().map(|s| J::String(s.clone())).collect())
    }

    #[test]
    fn collada_writer_text_matches_the_js_oracle() {
        let o = j(include_str!("export_collada_oracle.json"));
        assert_eq!(strs(&[xml_text("a<b>&\"c\u{1}\u{b}\u{c}\u{e}\u{1f}\u{fffe}\u{ffff}"), xml_text("plain")]), o["xmlText"]);
        assert_eq!(strs(&[fx(1.0 / 3.0), fx(-0.0), fx(1e-13), fx(123456789012345.0), fx(2.5), fx(4.125000000000001)]), o["fx"]);
        assert_eq!(
            strs(&[nc_name("My Model 1"), nc_name("1st"), nc_name(""), nc_name("a/b.c-d_e"), nc_name("model-1"), nc_name("Ünïcode name")]),
            o["ncName"]
        );
        assert_eq!(
            name_extra("My <Model>", "<extra><technique profile=\"x\"><a>1</a></technique></extra>"),
            o["nameExtra"].as_str().unwrap_or("")
        );
        assert_eq!(
            row_major(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 30.0, 1.0]),
            o["rowMajor"].as_str().unwrap_or("")
        );
        assert_eq!(source_xml("g1-pos", &[1.0, 2.0, 3.0, 4.5, 5.0, 6.0], None), o["source"].as_str().unwrap_or(""));

        let geo = geometry_xml(
            "g1",
            "Quad Box",
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0],
            &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
            &[
                GeomSet { material: Some("mat-0"), vcount: Some(&[4.0]), p: &[0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 3.0, 0.0] },
                GeomSet { material: None, vcount: None, p: &[0.0, 0.0, 1.0, 0.0, 2.0, 0.0] },
            ],
            &[0.0, 1.0, 2.0, 3.0],
            None,
        );
        assert_eq!(geo, o["geometry"].as_str().unwrap_or(""));
        let geo_min = geometry_xml("g2", "Tri", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], &[], &[], &[], None);
        assert_eq!(geo_min, o["geometryMin"].as_str().unwrap_or(""));
        assert_eq!(instance_geometry_xml("g1", &["mat-0".to_string(), "mat-1".to_string()]), o["instance"].as_str().unwrap_or(""));
        assert_eq!(instance_geometry_xml("g2", &[]), o["instanceNone"].as_str().unwrap_or(""));
        let m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 5.0, 6.0, 7.0, 1.0];
        assert_eq!(
            node_xml("n1", "Node A", Some(&m), "<instance_geometry url=\"#g1\"></instance_geometry>", "<extra/>"),
            o["node"].as_str().unwrap_or("")
        );
        assert_eq!(node_xml("n2", "Node 2", None, "", ""), o["nodeMin"].as_str().unwrap_or(""));
        let effects = vec![
            Effect { id: "e1".into(), rgb: [1.0, 0.5, 0.0], alpha: None },
            Effect { id: "e2".into(), rgb: [0.1, 0.2, 0.3], alpha: Some(0.4) },
            Effect { id: "e3".into(), rgb: [1.0, 1.0, 1.0], alpha: Some(1.0) },
        ];
        assert_eq!(effects_xml(&effects), o["effects"].as_str().unwrap_or(""));
        let mats = vec![
            Material { id: "m1".into(), name: "Mat <1>".into(), effect: "e1".into() },
            Material { id: "m2".into(), name: "Mat 2".into(), effect: "e2".into() },
        ];
        assert_eq!(materials_xml(&mats), o["materials"].as_str().unwrap_or(""));
        let ge = json!([
            geo_extra_xml(None),
            geo_extra_xml(Some(&Geo {
                lon: -2.5,
                lat: 51.5,
                alt: Some(12.0),
                altitude_mode: Some("absolute".into()),
                heading: Some(45.0),
                crs: Some("EPSG:4326".into())
            })),
            geo_extra_xml(Some(&Geo { lon: 1.0, lat: 2.0, altitude_mode: Some("evil".into()), ..Default::default() })),
            geo_extra_xml(Some(&Geo { lon: f64::NAN, lat: 0.0, ..Default::default() }))
        ]);
        assert_eq!(ge, o["geoExtra"]);

        let o_doc = Document {
            tool: "BimCraft <test>".into(),
            date: "2026-12-20T12:34:56.789Z".into(),
            effects: vec![Effect { id: "e1".into(), rgb: [0.0, 0.0, 1.0], alpha: None }],
            materials: vec![Material { id: "m1".into(), name: "Blue".into(), effect: "e1".into() }],
            geometries: vec![
                geometry_xml(
                    "g1",
                    "Box",
                    &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0],
                    &[],
                    &[GeomSet { material: Some("mat-0"), vcount: None, p: &[0.0, 0.0, 1.0, 0.0, 2.0, 0.0] }],
                    &[],
                    None,
                ),
                "<geometry id=\"g2\"/>".into(),
            ],
            library_nodes: vec!["<node id=\"ln1\"/>".into(), "<node id=\"ln2\"/>".into()],
            scene: "<node id=\"scene1\" name=\"Root\" type=\"NODE\"><instance_visual_scene url=\"#ln1\"/></node>".into(),
            extra: geo_extra_xml(Some(&Geo {
                lon: 10.0,
                lat: 20.0,
                alt: Some(0.0),
                altitude_mode: Some("clampToGround".into()),
                heading: Some(90.0),
                crs: None,
            })),
        };
        assert_eq!(strs(&document_parts(&o_doc)), o["parts"]);
        assert_eq!(document_xml(&o_doc), o["document"].as_str().unwrap_or(""));
        let min_doc =
            Document { tool: "T".into(), date: "2026-01-02T03:04:05.000Z".into(), scene: "<node id=\"s\"/>".into(), ..Default::default() };
        assert_eq!(document_xml(&min_doc), o["documentMin"].as_str().unwrap_or(""));

        let k1 = kml_model(&Kml {
            name: "Building <1>".into(),
            href: "models/model.dae".into(),
            lon: -2.5,
            lat: 51.5,
            alt: Some(15.0),
            altitude_mode: Some("absolute".into()),
            heading: Some(-90.0),
        });
        assert_eq!(k1, o["kml"].as_str().unwrap_or(""));
        let k2 = kml_model(&Kml {
            name: "M".into(),
            href: "m.dae".into(),
            lon: 1.0,
            lat: 2.0,
            alt: None,
            altitude_mode: Some("evil".into()),
            heading: Some(725.5),
        });
        assert_eq!(k2, o["kml2"].as_str().unwrap_or(""));
    }
}
