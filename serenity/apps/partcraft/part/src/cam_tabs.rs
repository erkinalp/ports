//! cam-tabs.js — holding tabs placed by hand on a Contour's path (0.14 MW.472), the part slice PAR-003 needs of it:
//! [`clean_tab_at`]. A tab is `{ loop index, s }`: s = the share (0..1) of that path's length, measured along the path
//! as the offset makes it, so a saved job means the same place whatever the cut order. The path helpers
//! (`pointAtShare`, `cornerSpans`, `zonesOf`, `tabPieces`, …) need cam-offset.js and remain for a later slice.

use crate::js;
use crate::jv;
use serde_json::Value;

/// `cleanTabAt(a)`: the list kept (only whole loop indexes 0..255 and shares 0..1), or None for none.
pub fn clean_tab_at(a: Option<&Value>) -> Option<Vec<Value>> {
    let a = a?.as_array()?;
    if a.len() > 256 {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for e in a {
        let Some(pair) = e.as_array().filter(|p| p.len() == 2) else { return None };
        let Some(lo) = pair[0].as_f64().filter(|x| js::is_integer(*x) && *x >= 0.0 && *x < 256.0) else { return None };
        let Some(hi) = pair[1].as_f64().filter(|x| x.is_finite() && *x >= 0.0 && *x <= 1.0) else { return None };
        out.push(Value::Array(vec![jv::num(js::round(lo)), jv::num(hi)]));
    }
    Some(out)
}
