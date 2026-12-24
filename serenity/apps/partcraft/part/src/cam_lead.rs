//! cam-lead.js — the lead-in and lead-out of a Contour (0.15 MW.742), the part slice PAR-003 needs of it: the kinds
//! `arc` | `none` | `square` | `tangent`, the default length of a line lead and [`new_lead`]. The prim builder and the
//! clearance check (`leadPrim`, `leadClear`, `heightUnder`) need cam-offset.js and remain for a later slice.

use crate::jv;
use serde_json::Value;

/// The lead kinds; `arc` is a quarter circle, `square` a straight line square to travel, `tangent` a straight line along
/// it, `none` no lead.
pub const LEAD_KINDS: [&str; 4] = ["arc", "none", "square", "tangent"];
/// mm, a line lead with no length typed.
pub const LEAD_LENGTH: f64 = 5.0;

/// `newLead(p)`: true when an operation asks for anything but the two arcs it always had.
pub fn new_lead(p: &Value) -> bool {
    jv::truthy(p.get("leadIn")) || jv::truthy(p.get("leadOut")) || p.get("startAt").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}
