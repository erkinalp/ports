//! e57.js (0.6 PF.1 / 0.8 PF.1): E57 scans (ASTM E2807) — the file's XML section (`parse_xml`, `e57_contents`,
//! `e57_detail`) and our own in-process reader (`decode_e57_native`: the paged file, the CompressedVector sections of
//! data packets, the bit-packed codecs, poses, colours / intensity, the pictures). The web-e57 fallback and the page
//! Worker of `readE57` are the browser's; `E57_MAX_POINTS` is its one-string cap.

use crate::js::{hypot, jnum, max, min, num_to_string, round, str_to_number};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The most points web-e57's one-string answer holds (`E57_MAX_POINTS`).
pub const E57_MAX_POINTS: usize = 6_000_000;
/// The physical page size (`PAGE`).
pub const PAGE: usize = 1024;
/// The logical bytes in a page (`PAYLOAD`).
pub const PAYLOAD: usize = 1020;

/// An E57 failure: its `code` (`bad`, `empty`, `unsupported`), the technical `detail` and a point count `n`.
#[derive(Clone, Debug, PartialEq)]
pub struct E57Error {
    pub code: &'static str,
    pub detail: Option<String>,
    pub n: Option<f64>,
}

impl E57Error {
    pub fn new(code: &'static str, detail: Option<String>, n: Option<f64>) -> E57Error {
        E57Error { code, detail, n }
    }
}

fn bad(detail: impl Into<String>) -> E57Error {
    E57Error::new("bad", Some(detail.into()), None)
}

fn unsupported(detail: impl Into<String>) -> E57Error {
    E57Error::new("unsupported", Some(detail.into()), None)
}

// --------------------------------------------------------------------- the file's XML section
/// An XML element: its name, attributes, children and text.
#[derive(Clone, Debug, Default)]
pub struct XmlNode {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub kids: Vec<XmlNode>,
    pub text: String,
}

fn decode_entities(s: &str) -> String {
    const ENT: [(&str, char); 5] = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&'), ("&quot;", '"'), ("&apos;", '\'')];
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < s.len() {
        if s.as_bytes()[i] == b'&' {
            let rest = &s[i..];
            let mut hit = None;
            for (pat, ch) in ENT {
                if rest.starts_with(pat) {
                    hit = Some((pat.len(), ch));
                    break;
                }
            }
            if let Some((len, ch)) = hit {
                out.push(ch);
                i += len;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_attrs(tag: &str, attrs: &mut BTreeMap<String, String>) {
    let bytes = tag.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let start = pos;
        let mut i = pos;
        while i < bytes.len() {
            let c = tag[i..].chars().next().unwrap_or('\0');
            if c.is_whitespace() || c == '=' {
                break;
            }
            i += c.len_utf8();
        }
        let key = &tag[pos..i];
        if !key.is_empty() {
            let mut j = i;
            while j < bytes.len() {
                let c = tag[j..].chars().next().unwrap_or('\0');
                if c.is_whitespace() {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() {
                    let c = tag[j..].chars().next().unwrap_or('\0');
                    if c.is_whitespace() {
                        j += c.len_utf8();
                    } else {
                        break;
                    }
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let q = bytes[j];
                    let vstart = j + 1;
                    let mut k = vstart;
                    while k < bytes.len() && bytes[k] != q {
                        k += 1;
                    }
                    if k < bytes.len() {
                        attrs.insert(key.to_string(), decode_entities(&tag[vstart..k]));
                        pos = k + 1;
                        continue;
                    }
                }
            }
        }
        if start < bytes.len() {
            let c = tag[start..].chars().next().unwrap_or('\0');
            pos = start + c.len_utf8();
        } else {
            break;
        }
    }
}

struct Flat {
    name: String,
    attrs: BTreeMap<String, String>,
    kids: Vec<usize>,
    text: String,
}

fn build_tree(flat: &[Flat], i: usize) -> XmlNode {
    let f = &flat[i];
    XmlNode {
        name: f.name.clone(),
        attrs: f.attrs.clone(),
        kids: f.kids.iter().map(|&k| build_tree(flat, k)).collect(),
        text: f.text.clone(),
    }
}

/// `parseXml(s)`: a small XML reader — elements, attributes, text and CDATA; comments and processing instructions are
/// skipped; the five entities are decoded.
pub fn parse_xml(s: &str) -> XmlNode {
    let bytes = s.as_bytes();
    let mut flat: Vec<Flat> = vec![Flat { name: "#root".to_string(), attrs: BTreeMap::new(), kids: Vec::new(), text: String::new() }];
    let mut stack: Vec<usize> = vec![0];
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = s[i..].find('<') else { break };
        let lt = i + rel;
        if lt > i
            && let Some(top) = stack.last().copied()
        {
            flat[top].text.push_str(&decode_entities(&s[i..lt]));
        }
        let rest = &s[lt..];
        if rest.starts_with("<!--") {
            i = match s[lt..].find("-->") {
                Some(e) => lt + e + 3,
                None => bytes.len(),
            };
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            match s[lt..].find("]]>") {
                Some(e) => {
                    if let Some(top) = stack.last().copied() {
                        flat[top].text.push_str(&s[lt + 9..lt + e]);
                    }
                    i = lt + e + 3;
                }
                None => {
                    if let Some(top) = stack.last().copied() {
                        flat[top].text.push_str(&s[lt + 9..]);
                    }
                    i = bytes.len();
                }
            }
            continue;
        }
        let b1 = bytes.get(lt + 1).copied();
        if b1 == Some(b'?') || b1 == Some(b'!') {
            i = match s[lt..].find('>') {
                Some(e) => lt + e + 1,
                None => bytes.len(),
            };
            continue;
        }
        let Some(gtrel) = s[lt..].find('>') else { break };
        let gt = lt + gtrel;
        let tag = &s[lt + 1..gt];
        i = gt + 1;
        if tag.starts_with('/') {
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        let self_closing = tag.ends_with('/');
        let name_end = tag.char_indices().find(|(_, c)| c.is_whitespace() || *c == '/' || *c == '>').map_or(tag.len(), |(k, _)| k);
        let name = &tag[..name_end];
        let mut attrs = BTreeMap::new();
        parse_attrs(tag, &mut attrs);
        let idx = flat.len();
        flat.push(Flat { name: name.to_string(), attrs, kids: Vec::new(), text: String::new() });
        if let Some(parent) = stack.last().copied() {
            flat[parent].kids.push(idx);
        }
        if !self_closing {
            stack.push(idx);
        }
    }
    build_tree(&flat, 0)
}

fn kid<'a>(n: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    n.kids.iter().find(|k| k.name == name)
}

fn kid_opt<'a>(n: Option<&'a XmlNode>, name: &str) -> Option<&'a XmlNode> {
    n.and_then(|n| kid(n, name))
}

fn num_node(n: Option<&XmlNode>) -> f64 {
    match n {
        Some(n) if !n.text.trim().is_empty() => str_to_number(n.text.trim()),
        _ => 0.0,
    }
}

fn attr_num(n: Option<&XmlNode>, key: &str) -> f64 {
    let s = n.and_then(|x| x.attrs.get(key)).map(|s| s.as_str()).unwrap_or("");
    if s.is_empty() { 0.0 } else { str_to_number(s) }
}

/// `e57Contents(xml)`: the scans, pictures and coordinate metadata named in an E57 XML section; null when there is no
/// `e57Root`.
pub fn e57_contents(xml: &str) -> Option<Value> {
    let doc = parse_xml(xml);
    let root = kid(&doc, "e57Root")?;
    let scans: Vec<Value> = match kid(root, "data3D") {
        Some(d) => d
            .kids
            .iter()
            .filter(|k| k.name == "vectorChild")
            .map(|s| {
                let pts = kid(s, "points");
                let pose = kid(s, "pose");
                let r = kid_opt(pose, "rotation");
                let tr = kid_opt(pose, "translation");
                let rot: Vec<Value> = ["w", "x", "y", "z"]
                    .iter()
                    .map(|a| {
                        jnum(match r {
                            Some(r) => num_node(kid(r, a)),
                            None => {
                                if *a == "w" {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                        })
                    })
                    .collect();
                let trans: Vec<Value> = ["x", "y", "z"]
                    .iter()
                    .map(|a| {
                        jnum(match tr {
                            Some(tr) => num_node(kid(tr, a)),
                            None => 0.0,
                        })
                    })
                    .collect();
                let fields: Vec<Value> =
                    kid_opt(pts, "prototype").map(|p| p.kids.iter().map(|k| Value::String(k.name.clone())).collect()).unwrap_or_default();
                json!({
                    "name": kid(s, "name").map(|n| n.text.trim().to_string()).unwrap_or_default(),
                    "points": jnum(attr_num(pts, "recordCount")),
                    "fields": fields,
                    "pose": if pose.is_some() { json!({ "rotation": rot, "translation": trans }) } else { Value::Null }
                })
            })
            .collect(),
        None => Vec::new(),
    };
    let images = match kid(root, "images2D") {
        Some(im) => im.kids.iter().filter(|k| k.name == "vectorChild").count(),
        None => 0,
    };
    let crs = kid(root, "coordinateMetadata").map(|n| n.text.trim().to_string()).filter(|s| !s.is_empty());
    Some(json!({
        "scans": scans,
        "images": jnum(images as f64),
        "crs": crs.map_or(Value::Null, Value::String)
    }))
}

#[derive(Clone, Debug)]
struct DField {
    name: String,
    kind: &'static str,
    bits: u32,
    min: f64,
    scale: f64,
    offset: f64,
}

#[derive(Clone, Debug)]
struct DPose {
    rotation: [f64; 4],
    translation: [f64; 3],
}

#[derive(Clone, Debug)]
struct DScan {
    name: String,
    points: f64,
    offset: f64,
    fields: Vec<DField>,
    pose: Option<DPose>,
    color_limits: Option<[Option<[f64; 2]>; 3]>,
    intensity_limit: Option<[f64; 2]>,
}

#[derive(Clone, Debug)]
struct DPicture {
    name: String,
    representation: String,
    mime: String,
    width: f64,
    height: f64,
    offset: f64,
    length: f64,
    pose: Option<DPose>,
    focal_length: Option<f64>,
    pixel_width: Option<f64>,
    pixel_height: Option<f64>,
}

#[derive(Clone, Debug)]
struct Detail {
    scans: Vec<DScan>,
    pictures: Vec<DPicture>,
    crs: Option<String>,
    image_count: f64,
}

fn nu(a: Option<&String>, d: f64) -> f64 {
    match a {
        None => d,
        Some(s) if s.is_empty() => d,
        Some(s) => str_to_number(s),
    }
}

fn field_of(k: &XmlNode) -> Result<DField, E57Error> {
    let t = k.attrs.get("type").map(|s| s.as_str());
    match t {
        Some("Float") => {
            let kind = if k.attrs.get("precision").map(|s| s.as_str()) == Some("single") { "f32" } else { "f64" };
            Ok(DField { name: k.name.clone(), kind, bits: 0, min: 0.0, scale: 1.0, offset: 0.0 })
        }
        Some("Integer") | Some("ScaledInteger") => {
            let scaled = t == Some("ScaledInteger");
            let min_v = nu(k.attrs.get("minimum"), -(2f64.powi(63)));
            let max_v = nu(k.attrs.get("maximum"), 2f64.powi(63) - 1.0);
            let mut bits = 0u32;
            while bits < 64 && 2f64.powi(bits as i32) <= max_v - min_v {
                bits += 1;
            }
            Ok(DField {
                name: k.name.clone(),
                kind: "int",
                bits,
                min: min_v,
                scale: if scaled { nu(k.attrs.get("scale"), 1.0) } else { 1.0 },
                offset: if scaled { nu(k.attrs.get("offset"), 0.0) } else { 0.0 },
            })
        }
        other => Err(unsupported(format!("field type {}", other.unwrap_or("undefined")))),
    }
}

fn limits_of(node: &XmlNode, nmin: &str, nmax: &str) -> Option<[f64; 2]> {
    let lo = kid(node, nmin);
    let hi = kid(node, nmax);
    match (lo, hi) {
        (Some(lo), Some(hi)) => Some([num_node(Some(lo)), num_node(Some(hi))]),
        _ => None,
    }
}

fn pose_of(pose: Option<&XmlNode>) -> Option<DPose> {
    let pose = pose?;
    let r = kid(pose, "rotation");
    let tr = kid(pose, "translation");
    let rot = ["w", "x", "y", "z"].map(|a| match r {
        Some(r) => num_node(kid(r, a)),
        None => {
            if a == "w" {
                1.0
            } else {
                0.0
            }
        }
    });
    let trans = ["x", "y", "z"].map(|a| match tr {
        Some(tr) => num_node(kid(tr, a)),
        None => 0.0,
    });
    Some(DPose { rotation: rot, translation: trans })
}

fn parse_detail(xml: &str) -> Result<Option<Detail>, E57Error> {
    let doc = parse_xml(xml);
    let Some(root) = kid(&doc, "e57Root") else { return Ok(None) };
    let mut scans: Vec<DScan> = Vec::new();
    if let Some(d) = kid(root, "data3D") {
        for s in d.kids.iter().filter(|k| k.name == "vectorChild") {
            let pts = kid(s, "points");
            let fields: Vec<DField> = match kid_opt(pts, "prototype") {
                Some(p) => p.kids.iter().map(field_of).collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            let cl = kid(s, "colorLimits");
            let il = kid(s, "intensityLimits");
            scans.push(DScan {
                name: kid(s, "name").map(|n| n.text.trim().to_string()).unwrap_or_default(),
                points: attr_num(pts, "recordCount"),
                offset: attr_num(pts, "fileOffset"),
                fields,
                pose: pose_of(kid(s, "pose")),
                color_limits: cl
                    .map(|cl| ["Red", "Green", "Blue"].map(|c| limits_of(cl, &format!("color{c}Minimum"), &format!("color{c}Maximum")))),
                intensity_limit: il.and_then(|il| limits_of(il, "intensityMinimum", "intensityMaximum")),
            });
        }
    }
    let mut pictures: Vec<DPicture> = Vec::new();
    if let Some(imgs) = kid(root, "images2D") {
        for im in imgs.kids.iter().filter(|k| k.name == "vectorChild") {
            for rep in ["pinholeRepresentation", "sphericalRepresentation", "cylindricalRepresentation", "visualReferenceRepresentation"] {
                let Some(r) = kid(im, rep) else { continue };
                let blob = kid(r, "jpegImage").or_else(|| kid(r, "pngImage"));
                let Some(blob) = blob else { continue };
                let has_kid = |name: &str| r.kids.iter().any(|k| k.name == name);
                pictures.push(DPicture {
                    name: kid(im, "name").map(|n| n.text.trim().to_string()).unwrap_or_default(),
                    representation: rep.replace("Representation", ""),
                    mime: if blob.name == "jpegImage" { "image/jpeg" } else { "image/png" }.to_string(),
                    width: num_node(kid(r, "imageWidth")),
                    height: num_node(kid(r, "imageHeight")),
                    offset: attr_num(Some(blob), "fileOffset"),
                    length: attr_num(Some(blob), "length"),
                    pose: pose_of(kid(im, "pose")),
                    focal_length: if has_kid("focalLength") { Some(num_node(kid(r, "focalLength"))) } else { None },
                    pixel_width: if has_kid("pixelWidth") { Some(num_node(kid(r, "pixelWidth"))) } else { None },
                    pixel_height: if has_kid("pixelHeight") { Some(num_node(kid(r, "pixelHeight"))) } else { None },
                });
                break;
            }
        }
    }
    let image_count = match kid(root, "images2D") {
        Some(im) => im.kids.iter().filter(|k| k.name == "vectorChild").count() as f64,
        None => 0.0,
    };
    let crs = kid(root, "coordinateMetadata").map(|n| n.text.trim().to_string()).filter(|s| !s.is_empty());
    Ok(Some(Detail { scans, pictures, crs, image_count }))
}

fn pose_json(p: &Option<DPose>) -> Value {
    match p {
        Some(p) => json!({
            "rotation": p.rotation.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
            "translation": p.translation.iter().map(|v| jnum(*v)).collect::<Vec<_>>()
        }),
        None => Value::Null,
    }
}

fn field_json(f: &DField) -> Value {
    if f.kind == "int" {
        json!({ "name": f.name, "kind": "int", "bits": jnum(f64::from(f.bits)), "min": jnum(f.min), "scale": jnum(f.scale), "offset": jnum(f.offset) })
    } else {
        json!({ "name": f.name, "kind": f.kind })
    }
}

fn lim_json(l: Option<[f64; 2]>) -> Value {
    match l {
        Some([a, b]) => json!([jnum(a), jnum(b)]),
        None => Value::Null,
    }
}

fn opt_num_json(v: Option<f64>) -> Value {
    match v {
        Some(x) => jnum(x),
        None => Value::Null,
    }
}

fn picture_json(p: &DPicture) -> Value {
    json!({
        "name": p.name, "representation": p.representation, "mime": p.mime,
        "width": jnum(p.width), "height": jnum(p.height),
        "offset": jnum(p.offset), "length": jnum(p.length),
        "pose": pose_json(&p.pose),
        "focalLength": opt_num_json(p.focal_length),
        "pixelWidth": opt_num_json(p.pixel_width),
        "pixelHeight": opt_num_json(p.pixel_height)
    })
}

fn scan_json(s: &DScan) -> Value {
    json!({
        "name": s.name,
        "points": jnum(s.points),
        "offset": jnum(s.offset),
        "fields": s.fields.iter().map(field_json).collect::<Vec<_>>(),
        "pose": pose_json(&s.pose),
        "colorLimits": match &s.color_limits { Some(cl) => Value::Array(cl.iter().map(|l| lim_json(*l)).collect()), None => Value::Null },
        "intensityLimit": lim_json(s.intensity_limit)
    })
}

/// `e57Detail(xml)`: everything the reader needs from the XML section — scans (fields with their kinds, limits, pose)
/// and pictures; null when there is no `e57Root`; `unsupported` for a field type the reader does not know.
pub fn e57_detail(xml: &str) -> Result<Option<Value>, E57Error> {
    let Some(d) = parse_detail(xml)? else { return Ok(None) };
    Ok(Some(json!({
        "scans": d.scans.iter().map(scan_json).collect::<Vec<_>>(),
        "pictures": d.pictures.iter().map(picture_json).collect::<Vec<_>>(),
        "crs": d.crs.map_or(Value::Null, Value::String),
        "imageCount": jnum(d.image_count)
    })))
}

// --------------------------------------------------------------------- the paged file and the packets
fn to_logical(p: f64) -> f64 {
    (p / PAGE as f64).floor() * PAYLOAD as f64 + (p % PAGE as f64)
}

fn to_physical(l: f64) -> f64 {
    (l / PAYLOAD as f64).floor() * PAGE as f64 + (l % PAYLOAD as f64)
}

fn u16_le(b: &[u8], o: usize) -> u32 {
    let g = |i: usize| b.get(i).copied().unwrap_or(0) as u32;
    g(o) | (g(o + 1) << 8)
}

fn u32_le(b: &[u8], o: usize) -> u32 {
    let g = |i: usize| b.get(i).copied().unwrap_or(0) as u32;
    g(o) | (g(o + 1) << 8) | (g(o + 2) << 16) | (g(o + 3) << 24)
}

fn u64_le(b: &[u8], o: usize) -> u64 {
    let mut v = 0u64;
    for i in 0..8 {
        v |= u64::from(b.get(o + i).copied().unwrap_or(0)) << (8 * i);
    }
    v
}

fn f64_le_opt(b: &[u8], o: usize) -> f64 {
    match b.get(o..o + 8) {
        Some(s) => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        None => f64::NAN,
    }
}

fn f32_le_opt(b: &[u8], o: usize) -> f64 {
    match b.get(o..o + 4) {
        Some(s) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
        None => f64::NAN,
    }
}

struct Paged<'a> {
    bytes: &'a [u8],
    length: f64,
    xml_offset: f64,
    xml_length: f64,
}

impl Paged<'_> {
    /// `read(l, n)`: n logical bytes from logical offset l (the page headers skipped); past the file is `bad`.
    fn read(&self, l: f64, n: f64) -> Result<Vec<u8>, E57Error> {
        if !(l >= 0.0) || !(n >= 0.0) || to_physical(l + max(n, 1.0) - 1.0) >= self.length {
            return Err(bad("a section runs past the end of the file"));
        }
        let p = to_physical(l) as usize;
        let in_page = PAYLOAD as f64 - (l % PAYLOAD as f64);
        if n <= in_page {
            let end = p.saturating_add(n as usize);
            return Ok(self.bytes.get(p..end).map(|s| s.to_vec()).unwrap_or_default());
        }
        let mut out = vec![0u8; n as usize];
        let mut got = 0usize;
        let mut at = l;
        while (got as f64) < n {
            let q = to_physical(at) as usize;
            let take = min(n - got as f64, PAYLOAD as f64 - (at % PAYLOAD as f64)) as usize;
            let take = take.min(out.len().saturating_sub(got)).min(self.bytes.len().saturating_sub(q));
            if take == 0 {
                break;
            }
            if let (Some(dst), Some(src)) = (out.get_mut(got..got + take), self.bytes.get(q..q + take)) {
                dst.copy_from_slice(src);
            }
            got += take;
            at += take as f64;
        }
        Ok(out)
    }
}

fn open_paged(bytes: &[u8]) -> Result<Paged<'_>, E57Error> {
    if bytes.len() < 48 || bytes.get(..8) != Some(b"ASTM-E57") {
        return Err(bad("not an E57 file"));
    }
    let major = u32_le(bytes, 8) as f64;
    let length = u64_le(bytes, 16) as f64;
    let xml_offset = u64_le(bytes, 24) as f64;
    let xml_length = u64_le(bytes, 32) as f64;
    let page = u64_le(bytes, 40) as f64;
    if major != 1.0 {
        return Err(unsupported(format!("E57 major version {}", num_to_string(major))));
    }
    if page != PAGE as f64 {
        return Err(unsupported(format!("page size {}", num_to_string(page))));
    }
    if length > bytes.len() as f64 || (length % PAGE as f64) != 0.0 {
        return Err(bad(format!("the file is cut off ({} of {} bytes)", bytes.len(), num_to_string(length))));
    }
    Ok(Paged { bytes, length, xml_offset, xml_length })
}

fn bits24(buf: &[u8], pos: usize, bits: usize) -> f64 {
    let i = pos >> 3;
    let sh = pos & 7;
    let g = |k: usize| buf.get(k).copied().unwrap_or(0) as u32;
    let mut v: u32 = g(i) | (g(i + 1) << 8) | (g(i + 2) << 16) | (g(i + 3) << 24);
    v >>= sh as u32;
    if sh != 0 {
        v |= g(i + 4) << (32 - sh as u32);
    }
    if bits == 32 { f64::from(v) } else { f64::from(v & ((1u32 << bits) - 1)) }
}

fn read_int(buf: &[u8], pos: usize, bits: usize) -> f64 {
    if bits <= 32 {
        return bits24(buf, pos, bits);
    }
    let mut r = 0.0f64;
    let mut got = 0usize;
    while got < bits {
        let take = usize::min(32, bits - got);
        r += bits24(buf, pos + got, take) * 2f64.powi(got as i32);
        got += take;
    }
    r
}

const NEEDED: [&str; 12] = [
    "cartesianX",
    "cartesianY",
    "cartesianZ",
    "sphericalRange",
    "sphericalAzimuth",
    "sphericalElevation",
    "cartesianInvalidState",
    "sphericalInvalidState",
    "colorRed",
    "colorGreen",
    "colorBlue",
    "intensity",
];

/// The answer of `decodeE57Native`: the scans, the points read and kept (their absolute metres after the poses), the
/// colours or intensity, the bounds of every point read, the pictures (their bytes) and the notes.
#[derive(Clone, Debug)]
pub struct E57Read {
    pub scans: Vec<Value>,
    pub count: f64,
    pub kept: usize,
    pub xyz: Vec<f64>,
    pub rgb: Option<Vec<u8>>,
    pub inten: Option<Vec<f64>>,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub images: f64,
    pub pictures: Vec<Value>,
    pub crs: Option<String>,
    pub notes: Vec<Value>,
}

impl E57Read {
    /// The JS result object as JSON (`xyz`, `rgb`, `inten` as number arrays; `reader: 'native'`).
    pub fn to_json(&self) -> Value {
        let nums = |v: &[f64]| Value::Array(v.iter().map(|x| jnum(*x)).collect());
        json!({
            "scans": self.scans,
            "count": jnum(self.count),
            "kept": jnum(self.kept as f64),
            "xyz": nums(&self.xyz),
            "rgb": match &self.rgb { Some(rgb) => Value::Array(rgb.iter().map(|b| jnum(f64::from(*b))).collect()), None => Value::Null },
            "inten": match &self.inten { Some(i) => nums(i), None => Value::Null },
            "min": nums(&self.min),
            "max": nums(&self.max),
            "images": jnum(self.images),
            "pictures": self.pictures,
            "crs": self.crs.as_ref().map_or(Value::Null, |s| Value::String(s.clone())),
            "notes": self.notes,
            "reader": "native"
        })
    }
}

/// `decodeE57Native(bytes, budget, report)`: the whole read of an E57's bytes, in-process, with no library.
/// `budget` thins the points evenly (a scan's own order); `report(fraction)` as the packets are read.
pub fn decode_e57_native(bytes: &[u8], budget: f64, mut report: Option<&mut dyn FnMut(f64)>) -> Result<E57Read, E57Error> {
    let f = open_paged(bytes)?;
    let xml_bytes = f.read(to_logical(f.xml_offset), f.xml_length)?;
    let xml = String::from_utf8_lossy(&xml_bytes).to_string();
    let Some(c) = parse_detail(&xml)? else { return Err(bad("no e57Root")) };
    let listed: f64 = c.scans.iter().map(|s| s.points).sum();
    if !(listed > 0.0) {
        return Err(E57Error::new("empty", None, None));
    }
    let has = |n: &str| c.scans.iter().any(|s| s.fields.iter().any(|q| q.name == n));
    let colour = has("colorRed") && has("colorGreen") && has("colorBlue");
    let grey = !colour && has("intensity");
    let cap = max(1.0, min(listed, budget.floor()));
    let rate = min(1.0, cap / listed);
    let cap_us = if cap.is_finite() && cap > 0.0 { cap as usize } else { 0 };
    let mut xyz: Vec<f64> = vec![0.0; cap_us * 3];
    let mut rgb: Option<Vec<u8>> = if colour { Some(vec![0u8; cap_us * 3]) } else { None };
    let mut inten: Option<Vec<f64>> = if grey { Some(vec![0.0; cap_us]) } else { None };
    let mut min_b = [f64::INFINITY; 3];
    let mut max_b = [f64::NEG_INFINITY; 3];
    let mut read = 0.0f64;
    let mut kept = 0usize;
    let mut acc = 0.0f64;
    let mut done = 0.0f64;
    for s in &c.scans {
        if !(s.points > 0.0) {
            continue;
        }
        let names: Vec<&str> = s.fields.iter().map(|q| q.name.as_str()).collect();
        let cart = ["cartesianX", "cartesianY", "cartesianZ"].iter().all(|n| names.iter().any(|x| x == n));
        let sph = ["sphericalRange", "sphericalAzimuth", "sphericalElevation"].iter().all(|n| names.iter().any(|x| x == n));
        if !cart && !sph {
            done += s.points;
            continue;
        }
        let r_mat: Option<[f64; 9]> = s.pose.as_ref().map(|p| {
            let [mut w, mut x, mut y, mut z] = p.rotation;
            let n0 = hypot(hypot(w, x), hypot(y, z));
            let n = if n0 == 0.0 || n0.is_nan() { 1.0 } else { n0 };
            w /= n;
            x /= n;
            y /= n;
            z /= n;
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ]
        });
        let t = s.pose.as_ref().map(|p| p.translation).unwrap_or([0.0, 0.0, 0.0]);
        let want: Vec<bool> = s.fields.iter().map(|q| NEEDED.contains(&q.name.as_str())).collect();
        let col_lim = |k: usize| -> [f64; 2] {
            if let Some(cl) = &s.color_limits
                && let Some(lim) = cl[k]
            {
                return lim;
            }
            let cname = ["colorRed", "colorGreen", "colorBlue"][k];
            let q = s.fields.iter().find(|z| z.name == cname);
            if let Some(q) = q
                && q.kind == "int"
            {
                return [q.min * q.scale + q.offset, (q.min + 2f64.powi(q.bits as i32) - 1.0) * q.scale + q.offset];
            }
            if q.is_some() { [0.0, 1.0] } else { [0.0, 255.0] }
        };
        let iq = s.fields.iter().find(|z| z.name == "intensity");
        let ilim: [f64; 2] = match s.intensity_limit {
            Some(l) => l,
            None => match iq {
                Some(q) if q.kind == "int" => [q.min * q.scale + q.offset, (q.min + 2f64.powi(q.bits as i32) - 1.0) * q.scale + q.offset],
                _ => [0.0, 1.0],
            },
        };
        let sec = f.read(to_logical(s.offset), 32.0)?;
        if sec.first().copied() != Some(1) {
            return Err(bad("a points section has the wrong id"));
        }
        let mut at = to_logical(u64_le(&sec, 16) as f64);
        let mut left = s.points;
        let nf = s.fields.len();
        let mut rest: Vec<Vec<u8>> = vec![Vec::new(); nf];
        let mut boff: Vec<usize> = vec![0; nf];
        let idx = |n: &str| -> i64 { s.fields.iter().position(|q| q.name == n).map_or(-1, |i| i as i64) };
        let ix = idx("cartesianX");
        let iy = idx("cartesianY");
        let iz = idx("cartesianZ");
        let ir = idx("sphericalRange");
        let ia = idx("sphericalAzimuth");
        let ie = idx("sphericalElevation");
        let i_bad_c = idx("cartesianInvalidState");
        let ibad = if i_bad_c >= 0 { i_bad_c } else { idx("sphericalInvalidState") };
        let icr = idx("colorRed");
        let icg = idx("colorGreen");
        let icb = idx("colorBlue");
        let ii = idx("intensity");
        while left > 0.0 {
            let h = f.read(at, 4.0)?;
            let len = (h.get(2).copied().unwrap_or(0) as usize | ((h.get(3).copied().unwrap_or(0) as usize) << 8)) + 1;
            if len < 4 {
                return Err(bad("a packet shorter than its header"));
            }
            let lenf = len as f64;
            if h.first().copied() != Some(1) {
                at += lenf;
                continue;
            }
            let pk = f.read(at, lenf)?;
            let nb = u16_le(&pk, 4) as usize;
            if nb != nf {
                return Err(bad(format!("a packet holds {nb} streams for {nf} fields")));
            }
            let mut off = 6 + 2 * nb;
            let mut bufs: Vec<Vec<u8>> = Vec::with_capacity(nb);
            for j in 0..nb {
                let l = u16_le(&pk, 6 + 2 * j) as usize;
                if off + l > len {
                    return Err(bad("a stream runs past its packet"));
                }
                let part = pk.get(off..off + l).unwrap_or(&[]);
                off += l;
                if !rest[j].is_empty() {
                    let mut m = rest[j].clone();
                    m.extend_from_slice(part);
                    bufs.push(m);
                } else {
                    bufs.push(part.to_vec());
                }
            }
            let size: Vec<usize> = s
                .fields
                .iter()
                .map(|q| {
                    if q.kind == "f64" {
                        64
                    } else if q.kind == "f32" {
                        32
                    } else {
                        q.bits as usize
                    }
                })
                .collect();
            let mut n = left;
            for j in 0..nf {
                if size[j] > 0 {
                    let avail = (bufs[j].len() * 8) as f64 - boff[j] as f64;
                    n = min(n, (avail / size[j] as f64).floor());
                }
            }
            let ni = if n > 0.0 { n as usize } else { 0 };
            let col = |j: usize| -> Vec<f64> {
                let q = &s.fields[j];
                let mut out = vec![0.0f64; ni];
                if !want.get(j).copied().unwrap_or(false) {
                    return out;
                }
                let buf = &bufs[j];
                let b0 = boff[j];
                if q.kind == "f64" || q.kind == "f32" {
                    let w = if q.kind == "f64" { 8usize } else { 4usize };
                    let o0 = b0 >> 3;
                    for k in 0..ni {
                        let o = o0 + k * w;
                        out[k] = if q.kind == "f64" { f64_le_opt(buf, o) } else { f32_le_opt(buf, o) };
                    }
                } else if q.bits == 0 {
                    let v = q.min * q.scale + q.offset;
                    for x in out.iter_mut() {
                        *x = v;
                    }
                } else {
                    let bits = q.bits as usize;
                    for k in 0..ni {
                        let rv = read_int(buf, b0 + k * bits, bits);
                        out[k] = (rv + q.min) * q.scale + q.offset;
                    }
                }
                out
            };
            let c_vec = |i: i64| -> Option<Vec<f64>> { if i >= 0 { Some(col(i as usize)) } else { None } };
            let cx = if cart { c_vec(ix) } else { None };
            let cy = if cart { c_vec(iy) } else { None };
            let cz = if cart { c_vec(iz) } else { None };
            let crr = if !cart { c_vec(ir) } else { None };
            let caa = if !cart { c_vec(ia) } else { None };
            let cee = if !cart { c_vec(ie) } else { None };
            let cbad = c_vec(ibad);
            let ccr = c_vec(icr);
            let ccg = c_vec(icg);
            let ccb = c_vec(icb);
            let cii = c_vec(ii);
            for k in 0..ni {
                let (mut x, mut y, mut z);
                if cart {
                    x = cx.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                    y = cy.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                    z = cz.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                } else {
                    let rr = crr.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                    let a = caa.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                    let e = cee.as_ref().map_or(f64::NAN, |v| v.get(k).copied().unwrap_or(f64::NAN));
                    let ca = e.cos();
                    x = rr * ca * a.cos();
                    y = rr * ca * a.sin();
                    z = rr * e.sin();
                }
                if let Some(b) = &cbad
                    && b.get(k).copied().unwrap_or(0.0) != 0.0
                {
                    continue;
                }
                if !(x.is_finite() && y.is_finite() && z.is_finite()) {
                    continue;
                }
                if let Some(r) = &r_mat {
                    let xx = r[0] * x + r[1] * y + r[2] * z + t[0];
                    let yy = r[3] * x + r[4] * y + r[5] * z + t[1];
                    let zz = r[6] * x + r[7] * y + r[8] * z + t[2];
                    x = xx;
                    y = yy;
                    z = zz;
                } else {
                    x += t[0];
                    y += t[1];
                    z += t[2];
                }
                read += 1.0;
                if x < min_b[0] {
                    min_b[0] = x;
                }
                if x > max_b[0] {
                    max_b[0] = x;
                }
                if y < min_b[1] {
                    min_b[1] = y;
                }
                if y > max_b[1] {
                    max_b[1] = y;
                }
                if z < min_b[2] {
                    min_b[2] = z;
                }
                if z > max_b[2] {
                    max_b[2] = z;
                }
                acc += rate;
                if acc >= 1.0 && kept < cap_us {
                    acc -= 1.0;
                    if let Some(slot) = xyz.get_mut(kept * 3..kept * 3 + 3) {
                        slot[0] = x;
                        slot[1] = y;
                        slot[2] = z;
                    }
                    if let (Some(rgbv), Some(crv), Some(cgv), Some(cbv)) = (rgb.as_mut(), &ccr, &ccg, &ccb) {
                        for (q, arr) in [(0usize, crv), (1usize, cgv), (2usize, cbv)] {
                            let l = col_lim(q);
                            let sp_raw = l[1] - l[0];
                            let sp = if sp_raw == 0.0 || sp_raw.is_nan() { 1.0 } else { sp_raw };
                            let v = round(((arr.get(k).copied().unwrap_or(f64::NAN) - l[0]) / sp) * 255.0);
                            let c = max(0.0, min(255.0, v));
                            if let Some(slot) = rgbv.get_mut(kept * 3 + q) {
                                *slot = if c.is_nan() { 0 } else { c as u8 };
                            }
                        }
                    } else if let (Some(intv), Some(ci)) = (inten.as_mut(), &cii) {
                        let sp_raw = ilim[1] - ilim[0];
                        let sp = if sp_raw == 0.0 || sp_raw.is_nan() { 1.0 } else { sp_raw };
                        let v = round(((ci.get(k).copied().unwrap_or(f64::NAN) - ilim[0]) / sp) * 255.0);
                        if let Some(slot) = intv.get_mut(kept) {
                            *slot = max(0.0, min(255.0, v));
                        }
                    }
                    kept += 1;
                }
            }
            for j in 0..nb {
                let used = boff[j] + ni * size[j];
                rest[j] = bufs[j].get(used >> 3..).map(|s| s.to_vec()).unwrap_or_default();
                boff[j] = used & 7;
            }
            left -= n;
            done += n;
            at += lenf;
            if let Some(rep) = report.as_deref_mut() {
                rep(min(0.98, done / listed));
            }
        }
    }
    if read == 0.0 {
        return Err(E57Error::new("empty", None, None));
    }
    let mut pictures: Vec<Value> = Vec::new();
    for p in c.pictures.iter().take(64) {
        let attempt = (|| -> Option<Value> {
            let head = f.read(to_logical(p.offset), 16.0).ok()?;
            if head.first().copied().unwrap_or(1) != 0 {
                return None;
            }
            let hlen = u64_le(&head, 8) as f64;
            let len = min(p.length, hlen);
            let data = f.read(to_logical(p.offset) + 16.0, len).ok()?;
            let is_jpeg = data.first() == Some(&0xff) && data.get(1) == Some(&0xd8);
            let is_png =
                data.first() == Some(&0x89) && data.get(1) == Some(&0x50) && data.get(2) == Some(&0x4e) && data.get(3) == Some(&0x47);
            if (p.mime == "image/jpeg" && !is_jpeg) || (p.mime == "image/png" && !is_png) {
                return None;
            }
            let mut obj = picture_json(p);
            if let Some(o) = obj.as_object_mut() {
                o.insert("bytes".to_string(), Value::Array(data.iter().map(|b| jnum(f64::from(*b))).collect()));
            }
            Some(obj)
        })();
        if let Some(v) = attempt {
            pictures.push(v);
        }
    }
    let mut notes: Vec<Value> = Vec::new();
    if c.scans.len() > 1 {
        notes.push(json!({ "code": "scans", "n": jnum(c.scans.len() as f64) }));
    }
    if read < listed {
        notes.push(json!({ "code": "invalid", "n": jnum(listed - read) }));
    }
    if c.image_count > 0.0 {
        notes.push(json!({ "code": "images", "n": jnum(c.image_count) }));
    }
    if colour && has("intensity") {
        notes.push(json!({ "code": "intensity", "n": jnum(0.0) }));
    }
    let scans: Vec<Value> = c
        .scans
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "points": jnum(s.points),
                "fields": s.fields.iter().map(|q| Value::String(q.name.clone())).collect::<Vec<_>>(),
                "pose": pose_json(&s.pose)
            })
        })
        .collect();
    let kept_out = kept;
    xyz.truncate(kept_out * 3);
    if let Some(r) = rgb.as_mut() {
        r.truncate(kept_out * 3);
    }
    if let Some(i) = inten.as_mut() {
        i.truncate(kept_out);
    }
    Ok(E57Read {
        scans,
        count: read,
        kept: kept_out,
        xyz,
        rgb,
        inten,
        min: min_b,
        max: max_b,
        images: c.image_count,
        pictures,
        crs: c.crs.clone(),
        notes,
    })
}
