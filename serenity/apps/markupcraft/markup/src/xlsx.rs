//! `tables/xlsx.js` — THE Office Open XML workbook writer and the zip it lives in (MarkupCraft 0.10 BK.39; one copy for
//! every host). DOM-free.
//!
//! `writeXlsx(sheets, { title, creator, currency, created, stamp, compress })`; sheets and cells are the JS objects (JSON
//! values here): `{ name, cols: [widths], rows: [[cell…]…], freeze, filter }`, cell = null | text | number | `{ v, f, s }`.
//! Strings are inline (no shared-string table) and never formulas: text that a spreadsheet would take for a formula if
//! typed (`= + - @ \t \r` first) is stored with quotePrefix when it has no style of its own, so it shows as the text it is.
//! A formula is only ever what the caller gave as `f`; it carries its computed value. Styles: the STYLE keys below.
//! `filter: true` puts a filter on the header row over every column and row ('A1:F12'). The zip is deflated with
//! miniz when `compress`, else stored; `stamp: None` dates every entry 1980-01-01 so two writes are the same bytes.
//!
//!   write_xlsx_shared(sheets, &WriteOpts { .. }) · write_xlsx(sheets, title, compress, now_ms, zone) (the app's door:
//!   creator 'CadCraft', currency '$', created now, the zip dated now)

use crate::bcf::{ZipFile, zip_with};
use crate::js::{num_to_string, to_js_string, trim};
use serde_json::Value;

/// `STYLE`: style key → cellXfs index. `typed` / `typedHead`: text kept as typed (quotePrefix).
pub const STYLE: [(&str, u32); 12] = [
    ("none", 0),
    ("head", 1),
    ("qty", 2),
    ("pct", 3),
    ("rate", 4),
    ("money", 5),
    ("bold", 6),
    ("boldMoney", 7),
    ("text", 8),
    ("int", 9),
    ("typed", 10),
    ("typedHead", 11),
];

fn styles_xml(currency: &str) -> String {
    let c = crate::xlsx::xml_text(currency);
    let c = if c.is_empty() { "$".to_string() } else { currency.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;") };
    format!(
        r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<numFmts count="4"><numFmt numFmtId="164" formatCode="#,##0.00"/><numFmt numFmtId="165" formatCode="0.0#%"/><numFmt numFmtId="166" formatCode="&quot;{c}&quot;#,##0.00##"/><numFmt numFmtId="167" formatCode="&quot;{c}&quot;#,##0.00"/></numFmts>
<fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style="thin"><color auto="1"/></bottom><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="12">
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1"/>
<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="165" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="166" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="167" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>
<xf numFmtId="167" fontId="1" fillId="0" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1"/>
<xf numFmtId="49" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" quotePrefix="1"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1" quotePrefix="1"/>
</cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"##
    )
}

/// `xmlText(s)`: characters XML 1.0 forbids dropped, `& < > "` escaped.
pub fn xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let u = u32::from(c);
        let ok = u == 9 || u == 10 || u == 13 || (0x20..=0xd7ff).contains(&u) || (0xe000..=0xfffd).contains(&u) || u >= 0x10000;
        if !ok {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// `colName(i)` (0 → A).
pub fn col_name(i: usize) -> String {
    let mut s = Vec::new();
    let mut i = i.saturating_add(1);
    while i > 0 {
        let m = (i.saturating_sub(1)) % 26;
        s.push(char::from(b'A'.saturating_add(u8::try_from(m).unwrap_or(0))));
        i = i.saturating_sub(1) / 26;
    }
    s.iter().rev().collect()
}

/// `ref(r, c)`.
pub fn cell_ref(r: usize, c: usize) -> String {
    format!("{}{}", col_name(c), r.saturating_add(1))
}

/// `sheetName(name, used)`.
pub fn sheet_name(name: &str, used: &mut Vec<String>) -> String {
    let a: String = name.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') { ' ' } else { c }).collect();
    let b = a.trim_start_matches('\'').trim_end_matches('\'');
    let base0 = crate::js::slice16(trim(b), 31);
    let base = if base0.is_empty() { "Sheet".to_string() } else { base0 };
    let mut n = base.clone();
    let mut k = 2u64;
    while used.contains(&n.to_lowercase()) {
        let ks = k.to_string();
        let keep = 31usize.saturating_sub(ks.len()).saturating_sub(1);
        n = format!("{} {ks}", crate::js::slice16(&base, keep));
        k = k.saturating_add(1);
    }
    used.push(n.to_lowercase());
    n
}

fn num_str(n: f64) -> String {
    if n == 0.0 { "0".into() } else { num_to_string(n) }
}

fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(x) => to_js_string(x),
    }
}

fn style_index(s: Option<&Value>) -> u32 {
    s.and_then(Value::as_str).and_then(|k| STYLE.iter().find(|(n, _)| *n == k)).map_or(0, |(_, i)| *i)
}

/// Text a spreadsheet would run as a formula if a person typed it.
pub fn looks_like_formula(s: &str) -> bool {
    matches!(s.chars().next(), Some('=') | Some('+') | Some('-') | Some('@') | Some('\t') | Some('\r'))
}

/// `cellXml(v, r, c)`.
pub fn cell_xml(v: &Value, r: usize, c: usize) -> String {
    match v {
        Value::Null => return String::new(),
        Value::String(s) if s.is_empty() => return String::new(),
        _ => {}
    }
    let (cv, f, s): (Option<&Value>, Option<&Value>, Option<&Value>) = match v {
        Value::Object(o) => (o.get("v"), o.get("f"), o.get("s")),
        Value::Array(_) => (None, None, None),
        x => (Some(x), None, None),
    };
    let mut si = style_index(s);
    let at_of = |si: u32, r: usize, c: usize| -> String {
        format!(" r=\"{}\"{}", cell_ref(r, c), if si != 0 { format!(" s=\"{si}\"") } else { String::new() })
    };
    if crate::js::truthy(f) {
        let at = at_of(si, r, c);
        let val = match cv.and_then(Value::as_f64) {
            Some(x) if x.is_finite() && cv.is_some_and(Value::is_number) => format!("<v>{}</v>", num_str(x)),
            _ => String::new(),
        };
        return format!("<c{at}><f>{}</f>{val}</c>", xml_text(&js_string(f)));
    }
    if let Some(Value::Number(n)) = cv {
        let x = n.as_f64().unwrap_or(f64::NAN);
        let at = at_of(si, r, c);
        return if x.is_finite() { format!("<c{at}><v>{}</v></c>", num_str(x)) } else { String::new() };
    }
    let text = js_string(cv);
    if looks_like_formula(&text) {
        si = if si == 0 {
            10
        } else if si == 1 {
            11
        } else {
            si
        };
    }
    let at = at_of(si, r, c);
    format!("<c{at} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml_text(&text))
}

/// `sheetXml(sh)`.
pub fn sheet_xml(sh: &Value) -> String {
    let cols: String = sh
        .get("cols")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, w)| {
                    format!(
                        "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
                        i.saturating_add(1),
                        i.saturating_add(1),
                        to_js_string(w)
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let rows: String = sh
        .get("rows")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .enumerate()
                .map(|(r, row)| {
                    let cells: String =
                        row.as_array().map(|cs| cs.iter().enumerate().map(|(c, v)| cell_xml(v, r, c)).collect()).unwrap_or_default();
                    format!("<row r=\"{}\">{cells}</row>", r.saturating_add(1))
                })
                .collect()
        })
        .unwrap_or_default();
    let fz = sh.get("freeze");
    let freeze = if crate::js::truthy(fz) {
        let f = fz.cloned().unwrap_or(Value::Null);
        let next = match &f {
            Value::Number(n) => num_to_string(n.as_f64().unwrap_or(f64::NAN) + 1.0),
            x => format!("{}1", to_js_string(x)),
        };
        format!(
            "<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"{}\" topLeftCell=\"A{next}\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>",
            to_js_string(&f)
        )
    } else {
        String::new()
    };
    let range = filter_range(sh);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">{freeze}{}<sheetData>{rows}</sheetData>{}</worksheet>",
        if cols.is_empty() { String::new() } else { format!("<cols>{cols}</cols>") },
        if range.is_empty() { String::new() } else { format!("<autoFilter ref=\"{range}\"/>") }
    )
}

/// `filterRange(sh)`: `filter: true` puts a filter on the header row (the row above the frozen split, else row 1) over
/// every column and row: 'A1:F12'.
pub fn filter_range(sh: &Value) -> String {
    if !crate::js::truthy(sh.get("filter")) {
        return String::new();
    }
    let rows = sh.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let width = rows.iter().map(|r| r.as_array().map_or(0, |a| a.len())).max().unwrap_or(0);
    if width == 0 {
        return String::new();
    }
    let head = match sh.get("freeze").and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x != 0.0 => x.max(1.0),
        _ => 1.0,
    };
    let head_i = head as usize;
    let end_row = ((head as usize).max(rows.len())).saturating_sub(1);
    format!("{}:{}", cell_ref(head_i.saturating_sub(1), 0), cell_ref(end_row, width.saturating_sub(1)))
}

/// What `write_xlsx_shared` takes.
pub struct WriteOpts<'a> {
    pub title: &'a str,
    pub creator: &'a str,
    pub currency: &'a str,
    /// The workbook's creation time as W3CDTF (`2026-01-02T03:04:05Z`).
    pub created_iso: &'a str,
    /// The zip entries' date (None = 1980-01-01, repeatable bytes) and the zone it is expressed in.
    pub stamp_ms: Option<f64>,
    pub zone: cc_clock::Zone,
    pub compress: bool,
}

fn dollar_ref(r: &str) -> String {
    r.split(':')
        .map(|part| {
            let cut = part.find(|c: char| c.is_ascii_digit()).unwrap_or(part.len());
            format!("${}${}", &part[..cut], &part[cut..])
        })
        .collect::<Vec<_>>()
        .join(":")
}

/// `writeXlsx(sheets, options)` → the .xlsx bytes (the shared writer, `tables/xlsx.js`).
pub fn write_xlsx_shared(sheets: &[Value], o: &WriteOpts) -> Vec<u8> {
    let mut used: Vec<String> = Vec::new();
    let named: Vec<(String, &Value)> = sheets
        .iter()
        .map(|s| {
            let nm = match s.get("name") {
                None => "undefined".to_string(),
                Some(v) => to_js_string(v),
            };
            (sheet_name(&nm, &mut used), s)
        })
        .collect();
    let is_formula = |v: &Value| -> bool { v.is_object() && crate::js::truthy(v.get("f")) };
    let formulas = named.iter().any(|(_, s)| {
        s.get("rows")
            .and_then(Value::as_array)
            .is_some_and(|rows| rows.iter().any(|row| row.as_array().is_some_and(|cs| cs.iter().any(is_formula))))
    });
    let x = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let mut ct = format!(
        "{x}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>"
    );
    for i in 0..named.len() {
        ct.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
            i.saturating_add(1)
        ));
    }
    ct.push_str("<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>");
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>";
    let core = format!(
        "{x}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created></cp:coreProperties>",
        xml_text(o.title),
        xml_text(o.creator),
        o.created_iso
    );
    let app = format!(
        "{x}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>{}</Application></Properties>",
        xml_text(o.creator)
    );
    let mut wb = format!(
        "{x}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView/></bookViews><sheets>"
    );
    for (i, (n, _)) in named.iter().enumerate() {
        let k = i.saturating_add(1);
        wb.push_str(&format!("<sheet name=\"{}\" sheetId=\"{k}\" r:id=\"rId{k}\"/>", xml_text(n)));
    }
    wb.push_str("</sheets>");
    if named.iter().any(|(_, s)| !filter_range(s).is_empty()) {
        wb.push_str("<definedNames>");
        for (i, (n, s)) in named.iter().enumerate() {
            let r = filter_range(s);
            if !r.is_empty() {
                let q = n.replace('\'', "''");
                wb.push_str(&format!(
                    "<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{i}\" hidden=\"1\">{}{}</definedName>",
                    xml_text(&format!("'{q}'!")),
                    dollar_ref(&r)
                ));
            }
        }
        wb.push_str("</definedNames>");
    }
    if formulas {
        wb.push_str("<calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/>");
    }
    wb.push_str("</workbook>");
    let mut wr = format!("{x}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for i in 0..named.len() {
        let k = i.saturating_add(1);
        wr.push_str(&format!(
            "<Relationship Id=\"rId{k}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{k}.xml\"/>"
        ));
    }
    wr.push_str(&format!(
        "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
        named.len().saturating_add(1)
    ));
    let mut files = vec![
        ZipFile { name: "[Content_Types].xml".into(), data: ct.into_bytes() },
        ZipFile { name: "_rels/.rels".into(), data: rels.as_bytes().to_vec() },
        ZipFile { name: "docProps/core.xml".into(), data: core.into_bytes() },
        ZipFile { name: "docProps/app.xml".into(), data: app.as_bytes().to_vec() },
        ZipFile { name: "xl/workbook.xml".into(), data: wb.into_bytes() },
        ZipFile { name: "xl/_rels/workbook.xml.rels".into(), data: wr.into_bytes() },
        ZipFile { name: "xl/styles.xml".into(), data: styles_xml(o.currency).into_bytes() },
    ];
    for (i, (_, s)) in named.iter().enumerate() {
        files.push(ZipFile { name: format!("xl/worksheets/sheet{}.xml", i.saturating_add(1)), data: sheet_xml(s).into_bytes() });
    }
    match o.stamp_ms {
        Some(ms) => zip_with(&files, ms, o.zone, o.compress),
        None => zip_with(&files, 315532800000.0, cc_clock::Zone::Fixed(0), o.compress),
    }
}

/// `writeXlsx(sheets, {title, compress})` at time `now_ms`: the app's door to the shared writer (creator 'CadCraft',
/// currency '$', the workbook and the zip dated `now_ms`).
pub fn write_xlsx(sheets: &[Value], title: &str, compress: bool, now_ms: f64, zone: cc_clock::Zone) -> Vec<u8> {
    let created = crate::js::to_iso_s(now_ms).unwrap_or_default();
    write_xlsx_shared(
        sheets,
        &WriteOpts { title, creator: "CadCraft", currency: "$", created_iso: &created, stamp_ms: Some(now_ms), zone, compress },
    )
}
