//! pagesize.js — a PDF page's size in millimetres and inches, its nearest named paper size, and a set grouped by
//! size (MarkupCraft 0.10 SU.1805 / 0.11; the canonical module is `lib/pagesize/` and MarkupCraft and TakeoffCraft
//! carry the same copy). Sizes: ISO 216 A and B, ISO 269 C, ANSI/ASME Y14.1 A–E and the architectural ARCH A–E, as
//! the JS prints them; a page is compared as (short side, long side), so a landscape sheet matches its portrait size.

pub const IN: f64 = 25.4;
pub const DEFAULT_TOL_MM: f64 = 2.0;

/// One named size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub name: &'static str,
    pub series: &'static str,
    pub source: &'static str,
    pub w: f64,
    pub h: f64,
}

pub const SERIES_A: &str = "ISO 216:2007, table 1";
pub const SERIES_B: &str = "ISO 216:2007, table 2";
pub const SERIES_C: &str = "ISO 269:1985";
pub const SERIES_ANSI: &str = "ANSI/ASME Y14.1-2020 (decimal inch sheets)";
pub const SERIES_ARCH: &str = "architectural sheet sizes (US National CAD Standard, ASME Y14.1 list)";

/// The tables (`SIZES` in pagesize.js): ISO rows are millimetres, inch rows are inches × 25.4 at one decimal,
/// every row as (short side, long side).
pub static SIZES: &[Size] = &[
    Size { name: "A0", series: "ISO 216 A", source: SERIES_A, w: 841.0, h: 1189.0 },
    Size { name: "A1", series: "ISO 216 A", source: SERIES_A, w: 594.0, h: 841.0 },
    Size { name: "A2", series: "ISO 216 A", source: SERIES_A, w: 420.0, h: 594.0 },
    Size { name: "A3", series: "ISO 216 A", source: SERIES_A, w: 297.0, h: 420.0 },
    Size { name: "A4", series: "ISO 216 A", source: SERIES_A, w: 210.0, h: 297.0 },
    Size { name: "A5", series: "ISO 216 A", source: SERIES_A, w: 148.0, h: 210.0 },
    Size { name: "A6", series: "ISO 216 A", source: SERIES_A, w: 105.0, h: 148.0 },
    Size { name: "A7", series: "ISO 216 A", source: SERIES_A, w: 74.0, h: 105.0 },
    Size { name: "B0", series: "ISO 216 B", source: SERIES_B, w: 1000.0, h: 1414.0 },
    Size { name: "B1", series: "ISO 216 B", source: SERIES_B, w: 707.0, h: 1000.0 },
    Size { name: "B2", series: "ISO 216 B", source: SERIES_B, w: 500.0, h: 707.0 },
    Size { name: "B3", series: "ISO 216 B", source: SERIES_B, w: 353.0, h: 500.0 },
    Size { name: "B4", series: "ISO 216 B", source: SERIES_B, w: 250.0, h: 353.0 },
    Size { name: "B5", series: "ISO 216 B", source: SERIES_B, w: 176.0, h: 250.0 },
    Size { name: "B6", series: "ISO 216 B", source: SERIES_B, w: 125.0, h: 176.0 },
    Size { name: "C0", series: "ISO 269 C", source: SERIES_C, w: 917.0, h: 1297.0 },
    Size { name: "C1", series: "ISO 269 C", source: SERIES_C, w: 648.0, h: 917.0 },
    Size { name: "C2", series: "ISO 269 C", source: SERIES_C, w: 458.0, h: 648.0 },
    Size { name: "C3", series: "ISO 269 C", source: SERIES_C, w: 324.0, h: 458.0 },
    Size { name: "C4", series: "ISO 269 C", source: SERIES_C, w: 229.0, h: 324.0 },
    Size { name: "C5", series: "ISO 269 C", source: SERIES_C, w: 162.0, h: 229.0 },
    Size { name: "C6", series: "ISO 269 C", source: SERIES_C, w: 114.0, h: 162.0 },
    Size { name: "ANSI A", series: "ANSI", source: SERIES_ANSI, w: 215.9, h: 279.4 },
    Size { name: "ANSI B", series: "ANSI", source: SERIES_ANSI, w: 279.4, h: 431.8 },
    Size { name: "ANSI C", series: "ANSI", source: SERIES_ANSI, w: 431.8, h: 558.8 },
    Size { name: "ANSI D", series: "ANSI", source: SERIES_ANSI, w: 558.8, h: 863.6 },
    Size { name: "ANSI E", series: "ANSI", source: SERIES_ANSI, w: 863.6, h: 1117.6 },
    Size { name: "ARCH A", series: "ARCH", source: SERIES_ARCH, w: 228.6, h: 304.8 },
    Size { name: "ARCH B", series: "ARCH", source: SERIES_ARCH, w: 304.8, h: 457.2 },
    Size { name: "ARCH C", series: "ARCH", source: SERIES_ARCH, w: 457.2, h: 609.6 },
    Size { name: "ARCH D", series: "ARCH", source: SERIES_ARCH, w: 609.6, h: 914.4 },
    Size { name: "ARCH E", series: "ARCH", source: SERIES_ARCH, w: 914.4, h: 1219.2 },
];

/// `ptToMm(pt, userUnit)`.
pub fn pt_to_mm(pt: f64, user_unit: f64) -> f64 {
    let p = if pt.is_nan() || pt == 0.0 { 0.0 } else { pt };
    let u = if user_unit.is_nan() || user_unit == 0.0 { 1.0 } else { user_unit };
    p * u * IN / 72.0
}

/// A page's size as `pageSize` answers it (`near` flattened to `near_name` / `near_delta`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageSize {
    pub w_mm: f64,
    pub h_mm: f64,
    pub w_in: f64,
    pub h_in: f64,
    pub orient: &'static str,
    pub name: Option<&'static str>,
    pub series: Option<&'static str>,
    pub delta_mm: Option<f64>,
    pub near_name: Option<&'static str>,
    pub near_delta: Option<f64>,
    pub custom: bool,
}

impl Default for PageSize {
    fn default() -> Self {
        PageSize {
            w_mm: 0.0,
            h_mm: 0.0,
            w_in: 0.0,
            h_in: 0.0,
            orient: "portrait",
            name: None,
            series: None,
            delta_mm: None,
            near_name: None,
            near_delta: None,
            custom: true,
        }
    }
}

/// `+n.toFixed(1)`.
fn round1(n: f64) -> f64 {
    crate::jv::str_to_number(&cc_m3d::js::to_fixed(n, 1))
}

/// `pageSize({width, height, userUnit}, {tolMm})`; `None` for the defaults (user unit 1, tolerance 2 mm).
pub fn page_size(width: f64, height: f64, user_unit: f64, tol_mm: f64) -> PageSize {
    let w_mm = pt_to_mm(width, user_unit);
    let h_mm = pt_to_mm(height, user_unit);
    if !(w_mm > 0.0) || !(h_mm > 0.0) {
        return PageSize::default();
    }
    let lo = w_mm.min(h_mm);
    let hi = w_mm.max(h_mm);
    let mut best: Option<(&Size, f64)> = None;
    for s in SIZES {
        let d = (s.w - lo).abs().max((s.h - hi).abs());
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((s, d));
        }
    }
    let (near_name, near_delta) = match best {
        Some((s, d)) => (Some(s.name), Some(round1(d))),
        None => (None, None),
    };
    let hit = best.filter(|(_, d)| *d <= tol_mm);
    PageSize {
        w_mm,
        h_mm,
        w_in: w_mm / IN,
        h_in: h_mm / IN,
        orient: if (w_mm - h_mm).abs() < 1.0 {
            "square"
        } else if w_mm > h_mm {
            "landscape"
        } else {
            "portrait"
        },
        name: hit.map(|(s, _)| s.name),
        series: hit.map(|(s, _)| s.series),
        delta_mm: hit.map(|(_, d)| round1(d)),
        near_name,
        near_delta,
        custom: hit.is_none(),
    }
}

/// `trim(n, d)`: `String(+n.toFixed(d))`.
fn trim_num(n: f64, d: usize) -> String {
    crate::jv::num_str(crate::jv::str_to_number(&cc_m3d::js::to_fixed(n, d)))
}

/// `sizeText(info)`.
pub fn size_text(info: &PageSize) -> String {
    if !(info.w_mm > 0.0) {
        return String::new();
    }
    let d = if info.w_mm >= 100.0 { 0 } else { 1 };
    let a = trim_num(info.w_mm, d);
    let b = trim_num(info.h_mm, d);
    let c = cc_m3d::js::to_fixed(info.w_in, 2);
    let e = cc_m3d::js::to_fixed(info.h_in, 2);
    format!("{a} × {b} mm ({c} × {e} in)")
}

/// A group of pages of one size.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeGroup {
    pub id: String,
    pub name: Option<&'static str>,
    pub w_mm: f64,
    pub h_mm: f64,
    pub keys: Vec<String>,
    pub odd: bool,
}

/// `groupBySize([{key, info}])`: the biggest group first (ties: the one met first); every other group is odd.
pub fn group_by_size(items: &[(String, Option<PageSize>)]) -> Vec<SizeGroup> {
    let mut groups: Vec<SizeGroup> = Vec::new();
    for (key, info) in items {
        let Some(info) = info else { continue };
        let lo = info.w_mm.min(info.h_mm);
        let hi = info.w_mm.max(info.h_mm);
        let id = match info.name {
            Some(n) => n.to_string(),
            None => format!("custom:{}x{}", crate::jv::num_str(cc_m3d::js::round(lo)), crate::jv::num_str(cc_m3d::js::round(hi))),
        };
        if let Some(g) = groups.iter_mut().find(|g| g.id == id) {
            g.keys.push(key.clone());
        } else {
            groups.push(SizeGroup { id, name: info.name, w_mm: lo, h_mm: hi, keys: vec![key.clone()], odd: false });
        }
    }
    groups.sort_by(|a, b| b.keys.len().cmp(&a.keys.len()));
    for (i, g) in groups.iter_mut().enumerate() {
        g.odd = i > 0;
    }
    groups
}

/// One PDF page of the open set for the estimate workbook's "Page sizes" sheet.
pub struct SizeSheet {
    pub key: String,
    pub title: String,
    pub file: String,
    pub page: i64,
    pub info: PageSize,
}

/// `pageSizeRows()`: every PDF page's size name, mm/in text, orientation, rounded mm and whether its size is one of the
/// odd groups (all but the biggest). `key` links a row to its size group.
pub fn page_size_rows(sheets: &[SizeSheet]) -> Vec<serde_json::Value> {
    let items: Vec<(String, Option<PageSize>)> = sheets.iter().map(|s| (s.key.clone(), Some(s.info.clone()))).collect();
    let groups = group_by_size(&items);
    let mut odd_ids: Vec<String> = groups.iter().filter(|g| g.odd).flat_map(|g| g.keys.clone()).collect();
    odd_ids.sort();
    let custom = crate::i18n::t("psize.custom");
    sheets
        .iter()
        .map(|s| {
            let z = &s.info;
            let name = z.name.map(str::to_string).unwrap_or_else(|| custom.clone());
            let orient = crate::i18n::t(&format!("psize.orient.{}", z.orient));
            serde_json::json!({
                "title": s.title, "file": s.file, "page": s.page,
                "size": name, "mm": size_text(z), "orient": orient,
                "wMm": cc_m3d::js::round(z.w_mm * 10.0) / 10.0,
                "hMm": cc_m3d::js::round(z.h_mm * 10.0) / 10.0,
                "odd": odd_ids.binary_search(&s.key).is_ok(),
            })
        })
        .collect()
}

/// `sizeName(z)`: the paper name, or the custom word.
pub fn size_name(info: &PageSize, custom: &str) -> String {
    info.name.map(str::to_string).unwrap_or_else(|| custom.to_string())
}

/// `sizeNameOrient(z)`: `psize.named` with the name and the orientation word.
pub fn size_name_orient(info: &PageSize, custom: &str, orient: &str) -> String {
    crate::i18n::tf(
        "psize.named",
        &[("name", crate::i18n::F::S(size_name(info, custom))), ("orient", crate::i18n::F::S(orient.to_string()))],
    )
}

/// The sheet bar's size label: `sizeNameOrient(z) + ' · ' + sizeText(z)` (`sheet-list-ui.js`'s `showSheet`).
pub fn size_label(info: &PageSize, custom: &str, orient: &str) -> String {
    format!("{} · {}", size_name_orient(info, custom, orient), size_text(info))
}
