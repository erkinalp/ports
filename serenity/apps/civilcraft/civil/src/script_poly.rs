//! The script ops of `gis-poly.js` (`gp.*`): the polygon-set booleans, buffers, line clip and the small helpers.

use crate::gis_poly as g;
use crate::gis_poly::{Multi, Polygon, Ring};
use crate::gis_state::Pos;
use crate::js::{G, arr, jnum, numf};
use crate::script::{Call, Registry};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn p_of(v: Option<&Value>) -> Pos {
    let a = arr(v);
    vec![a.first().map_or(f64::NAN, |x| numf(Some(x))), a.get(1).map_or(f64::NAN, |x| numf(Some(x)))]
}
fn ring_of(v: Option<&Value>) -> Ring {
    arr(v).iter().map(|p| p_of(Some(p))).collect()
}
fn poly_of(v: Option<&Value>) -> Polygon {
    arr(v).iter().map(|r| ring_of(Some(r))).collect()
}
fn multi_of(v: Option<&Value>) -> Multi {
    arr(v).iter().map(|p| poly_of(Some(p))).collect()
}
fn pos_val(p: &Pos) -> Value {
    Value::Array(vec![jnum(p.g(0)), jnum(p.g(1))])
}
fn ring_val(r: &Ring) -> Value {
    Value::Array(r.iter().map(pos_val).collect())
}
fn poly_val(p: &Polygon) -> Value {
    Value::Array(p.iter().map(ring_val).collect())
}
fn multi_val(m: &Multi) -> Value {
    Value::Array(m.iter().map(poly_val).collect())
}
fn quarter(c: &Call, i: usize) -> usize {
    c.arg(i).and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(8)
}

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "gp.ringArea" => Some(Ok(jnum(g::ring_area(&ring_of(c.arg(0)))))),
        "gp.area" => Some(Ok(jnum(g::area(&multi_of(c.arg(0)))))),
        "gp.perimeter" => Some(Ok(jnum(g::perimeter(&multi_of(c.arg(0)))))),
        "gp.ringLen" => Some(Ok(jnum(g::ring_len(&ring_of(c.arg(0)))))),
        "gp.bbox" => {
            let b = g::bbox(&multi_of(c.arg(0)));
            Some(Ok(json!({ "minX": jnum(b.min_x), "minY": jnum(b.min_y), "maxX": jnum(b.max_x), "maxY": jnum(b.max_y) })))
        }
        "gp.pointIn" => Some(Ok(Value::Bool(g::point_in(&multi_of(c.arg(0)), c.num(1), c.num(2))))),
        "gp.onBoundary" => Some(Ok(Value::Bool(g::on_boundary(&multi_of(c.arg(0)), c.num(1), c.num(2), c.num(3))))),
        "gp.ptSegDist" => Some(Ok(jnum(g::pt_seg_dist(&p_of(c.arg(0)), &p_of(c.arg(1)), &p_of(c.arg(2)))))),
        "gp.segsCross" => Some(Ok(Value::Bool(g::segs_cross(&p_of(c.arg(0)), &p_of(c.arg(1)), &p_of(c.arg(2)), &p_of(c.arg(3)))))),
        "gp.segDist" => Some(Ok(jnum(g::seg_dist(&p_of(c.arg(0)), &p_of(c.arg(1)), &p_of(c.arg(2)), &p_of(c.arg(3)))))),
        "gp.circle" => Some(Ok(ring_val(&g::circle(c.num(0), c.num(1), c.num(2), quarter(c, 3))))),
        "gp.capsule" => Some(Ok(ring_val(&g::capsule(&p_of(c.arg(0)), &p_of(c.arg(1)), c.num(2), quarter(c, 3))))),
        "gp.union" => Some(Ok(multi_val(&g::union(&multi_of(c.arg(0)), &multi_of(c.arg(1)))))),
        "gp.intersect" => Some(Ok(multi_val(&g::intersect(&multi_of(c.arg(0)), &multi_of(c.arg(1)))))),
        "gp.difference" => Some(Ok(multi_val(&g::difference(&multi_of(c.arg(0)), &multi_of(c.arg(1)))))),
        "gp.unionAll" => {
            let list: Vec<Multi> = arr(c.arg(0)).iter().map(|m| multi_of(Some(m))).collect();
            Some(Ok(multi_val(&g::union_all(&list))))
        }
        "gp.clipLine" => {
            let parts: Vec<Vec<Pos>> = arr(c.arg(0)).iter().map(|p| arr(Some(p)).iter().map(|q| p_of(Some(q))).collect()).collect();
            let r = g::clip_line(&parts, &multi_of(c.arg(1)));
            let runs = |v: &Vec<Vec<Pos>>| Value::Array(v.iter().map(|p| Value::Array(p.iter().map(pos_val).collect())).collect());
            Some(Ok(json!({ "inside": runs(&r.inside), "outside": runs(&r.outside) })))
        }
        "gp.bufferPoint" => Some(Ok(multi_val(&g::buffer_point(&p_of(c.arg(0)), c.num(1), quarter(c, 2))))),
        "gp.bufferLine" => {
            let parts: Vec<Vec<Pos>> = arr(c.arg(0)).iter().map(|p| arr(Some(p)).iter().map(|q| p_of(Some(q))).collect()).collect();
            Some(Ok(multi_val(&g::buffer_line(&parts, c.num(1), quarter(c, 2)))))
        }
        "gp.bufferMulti" => Some(Ok(multi_val(&g::buffer_multi(&multi_of(c.arg(0)), c.num(1), quarter(c, 2))))),
        _ => None,
    }
}
