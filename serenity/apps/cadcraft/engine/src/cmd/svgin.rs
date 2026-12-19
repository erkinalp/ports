//! SVGIN (0.14.0 svgin-cmd.js, MW.310): an SVG drawing as objects a person can edit. The reader is
//! `cc_io_cad::svgread`, the objects are `cc_io_cad::svgin`.
//!
//! The command: choose the file, then the click where its lower-left corner goes; one undo step. A zipped SVG (.svgz)
//! opens the same way. The file comes from the host's file picker ([`crate::engine::Host::pick_text_file`], with the
//! reference's accept list); a host that has none hears what the command is for, as the reference says it where there
//! is no page.
//!
//! The reference's dialog (the size found, a width or a scale, loose objects or one block, the groups as layers) is
//! the window's: without it the command places loose objects at the file's own size on the current layer, which is
//! what the reference does where it has no dialog (`host.headless`).
//!
//! Bezier curves are splines in the reference. This tree has no spline object, so they are left out, and the command
//! says how many with the reference's own words for what a file had and the drawing did not get.

use std::rc::Rc;

use cc_cad::entity::{Entity, Geo, Poly, Vertex};
use cc_io_cad::svgin::{BuildOpts, PlaceOpts, Placed, build_objects, place_svg, scale_for, svg_text_of};
use cc_io_cad::svgread::{SvgData, SvgError, read_svg};

use crate::engine::{Ctx, Opts, Pick, PickedFile, R, Reply};
use crate::prompt::{CmdError, Kind};

/// The file types the picker shows (`pickFile`'s accept).
const ACCEPT: &str = ".svg,.svgz,image/svg+xml";

/// `mmOf(doc)`: `mmPerDrawingUnit(lunits, units) || 1` of units.js: millimetres in one drawing unit; a drawing in feet
/// and inches that names no unit counts in inches; 1 when the drawing does not say.
pub fn mm_of(meta: &cc_cad::Obj) -> f64 {
    let units = meta.get("units").filter(|v| cc_cad::js::truthy(Some(v))).map(cc_cad::js::to_js_string).unwrap_or_default().to_lowercase();
    let table = match units.as_str() {
        "millimeters" => Some(1.0),
        "centimeters" => Some(10.0),
        "meters" => Some(1000.0),
        "inches" => Some(25.4),
        "feet" => Some(304.8),
        "decimeters" => Some(100.0),
        "kilometers" => Some(1e6),
        "miles" => Some(1_609_344.0),
        "yards" => Some(914.4),
        "microns" => Some(0.001),
        "ussurveyfeet" => Some(1_200_000.0 / 3937.0),
        _ => None,
    };
    let lunits = cc_cad_geom::units::lunit_code(meta.get("lunits").map_or(2.0, cc_cad::js::to_number));
    table.unwrap_or(if cc_cad_geom::units::is_imperial_format(lunits) { 25.4 } else { 1.0 })
}

/// `svgError(e)`: the words for a reading error.
fn svg_error(c: &Ctx, e: SvgError) -> String {
    c.t(&format!("svgin.err.{}", e.0))
}

/// `skippedLine(skipped)`: what the file had that the drawing did not get, or nothing.
fn skipped_line(c: &Ctx, skipped: &[(String, usize)]) -> String {
    let parts: Vec<String> = skipped
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| {
            let key = match k.as_str() {
                "image" if *n == 1 => "svgin.skip.image.one".to_string(),
                "text" | "image" | "gradient" | "pattern" | "clip" | "use" => format!("svgin.skip.{k}"),
                _ => "svgin.skip.other".to_string(),
            };
            c.tv(&key, &[("n", n.to_string())])
        })
        .collect();
    if parts.is_empty() { String::new() } else { c.tv("svgin.skipped", &[("list", parts.join(", "))]) }
}

/// The outline the cursor carries: the file's box, its lower-left corner at the cursor.
fn outline(at: cc_geom::P2, w: f64, h: f64) -> Entity {
    let v = |i: f64, j: f64| Vertex::new(at.x + i * w, at.y + j * h, 0.0);
    Entity::new(Geo::Poly(Poly { pts: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)], closed: Some(true) }))
}

/// `bringInSvg(c, bytes, name)`: bring in a file's bytes: read, ask where, place. → what was placed (None: the file
/// could not be read, or no point was given).
pub async fn bring_in_svg(c: &Ctx, bytes: &[u8], name: &str) -> R<Option<Placed>> {
    let data: SvgData = match svg_text_of(bytes).and_then(|text| read_svg(&text)) {
        Ok(d) => d,
        Err(e) => {
            c.print(&svg_error(c, e));
            return Ok(None);
        }
    };
    let mm = mm_of(&c.doc().meta);
    let Some(k) = scale_for(None, None, &data, mm) else { return Ok(None) };
    // what the drawing cannot hold is known before the click: a file of nothing else changes nothing
    let cannot = {
        let built = build_objects(&data, &BuildOpts { k, ..BuildOpts::default() });
        let held = built.objects.iter().filter(|o| !matches!(Entity::from_value(o).geo, Geo::Other)).count();
        (held == 0).then_some(built.objects.len())
    };
    let left_out_line = |n: usize| {
        let mut skipped = data.skipped.clone();
        if n > 0 {
            skipped.push(("spline".into(), n));
        }
        skipped_line(c, &skipped)
    };
    if let Some(n) = cannot {
        c.print(&c.tv("svgin.done", &[("n", "0".into()), ("name", name.to_string())]));
        c.print(&left_out_line(n));
        return Ok(None);
    }
    let (w, h) = (data.w * k, data.h * k);
    c.preview(Some(Rc::new(move |_, cur| vec![outline(cur, w, h)])));
    let p = c.point(c.t("svgin.prompt.point"), Opts::default()).await?;
    c.preview(None);
    let Some(at) = p.point() else { return Ok(None) };
    let placed = {
        let mut d = c.sh().doc.borrow_mut();
        place_svg(&mut d, &data, &PlaceOpts { k, at, layers: false, block: None })
    };
    c.flush_notes();
    let r = placed.map_err(CmdError::Msg)?;
    let n = if r.block_name.is_some() { r.counts.total() } else { r.ids.len() };
    match &r.block_name {
        Some(b) => c.print(&c.tv("svgin.done.block", &[("block", b.clone()), ("n", n.to_string()), ("name", name.to_string())])),
        None => c.print(&c.tv("svgin.done", &[("n", n.to_string()), ("name", name.to_string())])),
    }
    let kinds: Vec<String> = r
        .counts
        .list()
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(kind, n)| c.tv(&format!("svgin.kind.{kind}"), &[("n", n.to_string())]))
        .collect();
    c.print(&c.tv("svgin.made", &[("list", kinds.join(", "))]));
    let sk = left_out_line(r.left_out);
    if !sk.is_empty() {
        c.print(&sk);
    }
    Ok(Some(r))
}

/// A file from the host's picker: None when the host has no picker, Some(None) when nothing was picked.
async fn pick_file(c: &Ctx) -> R<Option<Option<PickedFile>>> {
    let title = c.t("svgin.title");
    let p = c.sh().host.borrow_mut().pick_text_file(&title, ACCEPT);
    Ok(match p {
        Pick::Unsupported => None,
        Pick::Now(f) => Some(f),
        Pick::Later => Some(match c.ask(Kind::File, title, Opts::default()).await? {
            Reply::Files(f) => f.into_iter().next(),
            _ => None,
        }),
    })
}

/// `SVGIN` (SVGIMPORT).
pub async fn svgin(c: Ctx) -> R {
    let Some(picked) = pick_file(&c).await? else {
        c.print(&c.t("svgin.help"));
        return Ok(());
    };
    let Some(f) = picked else { return Ok(()) };
    bring_in_svg(&c, &f.bytes, &f.name).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn meta(v: Value) -> cc_cad::Obj {
        v.as_object().cloned().unwrap_or_default()
    }

    /// units.js `mmPerDrawingUnit(lunits, units) || 1` of 0.14.0 under node, for these drawings.
    #[test]
    fn millimetres_in_one_drawing_unit() {
        assert_eq!(mm_of(&meta(json!({}))), 1.0);
        assert_eq!(mm_of(&meta(json!({ "units": "Millimeters" }))), 1.0);
        assert_eq!(mm_of(&meta(json!({ "units": "inches" }))), 25.4);
        assert_eq!(mm_of(&meta(json!({ "units": "feet", "lunits": 2 }))), 304.8);
        assert_eq!(mm_of(&meta(json!({ "units": "meters" }))), 1000.0);
        assert_eq!(mm_of(&meta(json!({ "units": "microns" }))), 0.001);
        assert_eq!(mm_of(&meta(json!({ "lunits": 4 }))), 25.4);
        assert_eq!(mm_of(&meta(json!({ "lunits": 3, "units": "" }))), 25.4);
        assert_eq!(mm_of(&meta(json!({ "lunits": 4, "units": "meters" }))), 1000.0);
        assert_eq!(mm_of(&meta(json!({ "lunits": 2, "units": "parsecs" }))), 1.0);
        assert_eq!(mm_of(&meta(json!({ "lunits": null, "units": null }))), 1.0);
    }
}
