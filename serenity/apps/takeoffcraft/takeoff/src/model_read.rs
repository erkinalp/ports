//! `modeltakeoff/read.js` — the pure helpers of the model read (0.11 MT.1). The full `readModel(WebIFC, bytes, …)` is not
//! ported as JS: this host reads IFC through the workspace's shared Rust reader `lib/io-ifc` (cc_io_ifc), the one BimCraft
//! and DetailCraft already use (see the plan's K.8 direction note); the element loop lands in a later slice.
//!
//!   MESH_BUDGET = 1500000      triangles kept for drawing (24 bytes a vertex): past this the rest keep only their box
//!   box_mesh(b [x0, y0, z0, x1, y1, z1]) → { v (24 × x y z nx ny nz), i (36 indices) }   a box as a mesh with face normals
//!   linear_class(cls) → true for classes measured along their own long axis (beam, column, member, pile, railing, pipe
//!     segment, duct segment, cable segment, cable carrier segment, flow segment, reinforcing bar, tendon)
//!
//! The JS returns Float32Arrays: the numbers here are rounded to f32 and kept as numbers.

use serde_json::{Value, json};

pub const MESH_BUDGET: f64 = 1_500_000.0;

fn f32r(x: f64) -> f64 {
    (x as f32) as f64
}

/// `boxMesh(b)`: a box `[x0, y0, z0, x1, y1, z1]` as a mesh with face normals.
pub fn box_mesh(b: &[f64]) -> Value {
    let g = |i: usize| b.get(i).copied().unwrap_or(0.0);
    let (x0, y0, z0, x1, y1, z1) = (g(0), g(1), g(2), g(3), g(4), g(5));
    let faces: [[[f64; 3]; 4]; 6] = [
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
    ];
    let normals: [[f64; 3]; 6] = [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    let mut v: Vec<Value> = Vec::with_capacity(24 * 6);
    let mut i: Vec<Value> = Vec::with_capacity(36);
    for k in 0..6 {
        for j in 0..4 {
            let p = faces[k][j];
            let nn = normals[k];
            for x in [p[0], p[1], p[2], nn[0], nn[1], nn[2]] {
                v.push(Value::from(f32r(x)));
            }
        }
        let k4 = (k * 4) as i64;
        for idx in [k4, k4 + 1, k4 + 2, k4, k4 + 2, k4 + 3] {
            i.push(Value::from(idx));
        }
    }
    json!({ "v": v, "i": i })
}

/// `linearClass(cls)`: classes measured along their own long axis, not along a wall's face in plan.
pub fn linear_class(cls: &str) -> bool {
    [
        "IfcBeam",
        "IfcColumn",
        "IfcMember",
        "IfcPile",
        "IfcRailing",
        "IfcPipeSegment",
        "IfcDuctSegment",
        "IfcCableSegment",
        "IfcCableCarrierSegment",
        "IfcFlowSegment",
        "IfcReinforcingBar",
        "IfcTendon",
    ]
    .iter()
    .any(|p| cls.starts_with(p))
}
