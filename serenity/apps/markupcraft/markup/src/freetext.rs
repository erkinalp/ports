//! `freetext.js` — how another program's text box (PDF FreeText) looks: its text colour, size and weight (0.7.1 71.4).
//!
//! A FreeText annotation keeps its look in up to four places, and /C is NOT one of them. The order here is what other
//! readers show:
//!   1. the appearance stream /AP /N — what the other program drew (colour and size in effect at the first text shown,
//!      following q/Q, cm/Tm scaling and form XObjects it calls; invisible text (Tr 3) is skipped);
//!   2. /RC rich text — the first span/p/body style (color, font-size, font-weight, the font shorthand);
//!   3. /DS default style — the same CSS-style properties;
//!   4. /DA default appearance — `r g b rg`, `g g`, `c m y k k`, `/Font size Tf` (size 0 = auto → not a size).
//! Each value is taken from the first source that has it; nothing found → black text at 12 pt.
//!
//!   parse_da(str) → { color?, size?, face?, bold?, italic? }        parse_css(str) → the same for a DS string or a
//!   parse_rc(xhtml) → the same from span/p/body styles (inner first)   style attribute
//!   ap_text_look(bytes, xobject) → { color?, size? } | null   (xobject(name) → { bytes, xobject } | null for Do)
//!   free_text_look({ ap, rc, ds, da }) → { color: '#rrggbb', size, bold, italic, face }
//!   comps_hex(c) · face_of_name(name)   (the typeface is 'helv' | 'times' | 'courier')

use crate::js::truthy;
use regex::Regex;
use serde_json::{Map, Value, json};

fn re(src: &str, ci: bool) -> Option<Regex> {
    let mut b = regex::RegexBuilder::new(src);
    if ci {
        b.case_insensitive(true);
    }
    b.build().ok()
}

fn is_match(r: Option<&Regex>, s: &str) -> bool {
    r.is_some_and(|x| x.is_match(s))
}

fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => crate::js::to_js_string(x),
    }
}

fn hex2(v: f64) -> String {
    let x = v.round();
    let x = x.max(0.0).min(255.0) as u32;
    format!("{x:02x}")
}

fn rgb_hex(r: f64, g: f64, b: f64) -> String {
    format!("#{}{}{}", hex2(r * 255.0), hex2(g * 255.0), hex2(b * 255.0))
}

/// 1, 3 or 4 numbers (0–1) → '#rrggbb' (gray, RGB, CMYK).
pub fn comps_hex(c: &Value) -> Option<String> {
    let arr = c.as_array()?;
    let nums: Vec<f64> = arr.iter().map(|v| v.as_f64()).collect::<Option<Vec<f64>>>()?;
    if nums.iter().any(|x| !x.is_finite()) {
        return None;
    }
    match nums.len() {
        1 => Some(rgb_hex(nums[0], nums[0], nums[0])),
        3 => Some(rgb_hex(nums[0], nums[1], nums[2])),
        4 => {
            let k = 1.0 - nums[3];
            Some(rgb_hex((1.0 - nums[0]) * k, (1.0 - nums[1]) * k, (1.0 - nums[2]) * k))
        }
        _ => None,
    }
}

/// A font family or resource name → 'helv' | 'times' | 'courier', or None when it names none of them.
pub fn face_of_name(name: &str) -> Option<&'static str> {
    let v = name.to_lowercase().replace(['"', '\''], "");
    if is_match(re(r"cour|mono|consolas|^co(bo|ob)$", false).as_ref(), &v) {
        return Some("courier");
    }
    if is_match(re(r"^ti(ro|bo|it|bi)$|times|georgia|garamond|palatino|(^|[^-a-z])serif", false).as_ref(), &v) {
        return Some("times");
    }
    if is_match(re(r"^he(bo|ob)$|helv|arial|sans|calibri|verdana|tahoma", false).as_ref(), &v) {
        return Some("helv");
    }
    None
}

fn ok_size(v: f64) -> Option<f64> {
    if v.is_finite() && v > 0.0 { Some(v.max(2.0).min(300.0)) } else { None }
}

/// A CSS colour (#rgb, #rrggbb, rgb(r, g, b), a few names) → '#rrggbb'.
fn css_color(v: &str) -> Option<String> {
    let s = v.trim().to_lowercase();
    if let Some(m) = re(r"^#([0-9a-f]{6})$", false).as_ref().and_then(|r| r.captures(&s)) {
        return Some(format!("#{}", &m[1]));
    }
    if let Some(m) = re(r"^#([0-9a-f])([0-9a-f])([0-9a-f])$", false).as_ref().and_then(|r| r.captures(&s)) {
        return Some(format!("#{}{}{}{}{}{}", &m[1], &m[1], &m[2], &m[2], &m[3], &m[3]));
    }
    if let Some(m) = re(r"^rgb\(\s*([\d.]+)(%?)\s*,\s*([\d.]+)(%?)\s*,\s*([\d.]+)(%?)\s*\)$", false).as_ref().and_then(|r| r.captures(&s)) {
        let c = |n: &str, p: &str| -> f64 {
            let x = n.parse::<f64>().unwrap_or(0.0);
            if p.is_empty() { x } else { x * 2.55 }
        };
        return Some(format!("#{}{}{}", hex2(c(&m[1], &m[2])), hex2(c(&m[3], &m[4])), hex2(c(&m[5], &m[6]))));
    }
    match s.as_str() {
        "black" => Some("#000000".into()),
        "white" => Some("#ffffff".into()),
        "red" => Some("#ff0000".into()),
        "blue" => Some("#0000ff".into()),
        "green" => Some("#008000".into()),
        _ => None,
    }
}

/// "12pt", "16px", "1.2em" → points (em: of 12 pt).
fn css_size(v: &str) -> Option<f64> {
    let s = v.trim().to_lowercase();
    let m = re(r"^([\d.]+)\s*(pt|px|em)?$", false).as_ref()?.captures(&s)?;
    let n = m[1].parse::<f64>().ok()?;
    let unit = m.get(2).map(|x| x.as_str()).unwrap_or("");
    ok_size(if unit == "px" {
        n * 0.75
    } else if unit == "em" {
        n * 12.0
    } else {
        n
    })
}

/// `parseDA(str)`.
pub fn parse_da(str_in: &Value) -> Value {
    let s = s_of(Some(str_in));
    let mut out = Map::new();
    if let Some(m) = re(r"/([^\s/\[\]()<>]+)\s+[-+]?[\d.]+\s+Tf", false).as_ref().and_then(|r| r.captures(&s)) {
        let nm = m[1].to_string();
        if let Some(face) = face_of_name(&nm) {
            out.insert("face".into(), Value::from(face));
        }
        if is_match(re(r"^(HeBo|HeBO|TiBo|TiBI|CoBo|CoBO)$", false).as_ref(), &nm) || is_match(re(r"bold", true).as_ref(), &nm) {
            out.insert("bold".into(), Value::Bool(true));
        }
        if is_match(re(r"^(HeOb|HeBO|TiIt|TiBI|CoOb|CoBO)$", false).as_ref(), &nm) || is_match(re(r"italic|oblique", true).as_ref(), &nm) {
            out.insert("italic".into(), Value::Bool(true));
        }
    }
    let cleared = re(r"/[^\s/\[\]()<>]+", false).as_ref().map(|r| r.replace_all(&s, " ").to_string()).unwrap_or(s.clone());
    let toks: Vec<&str> = cleared.trim().split_whitespace().collect();
    let mut nums: Vec<f64> = Vec::new();
    let num_re = re(r"^[-+]?(\d+\.?\d*|\.\d+)$", false);
    for tk in toks {
        if is_match(num_re.as_ref(), tk) {
            if let Ok(n) = tk.parse::<f64>() {
                nums.push(n);
            }
            continue;
        }
        if tk == "Tf" {
            if let Some(sz) = nums.last().and_then(|n| ok_size(*n)) {
                out.insert("size".into(), Value::from(sz));
            }
        } else if tk == "rg" && nums.len() >= 3 {
            if let Some(hex) = comps_hex(&Value::Array(nums[nums.len() - 3..].iter().map(|n| Value::from(*n)).collect())) {
                out.insert("color".into(), Value::from(hex));
            }
        } else if tk == "g" && !nums.is_empty() {
            if let Some(hex) = comps_hex(&Value::Array(vec![Value::from(*nums.last().unwrap_or(&0.0))])) {
                out.insert("color".into(), Value::from(hex));
            }
        } else if tk == "k" && nums.len() >= 4 {
            if let Some(hex) = comps_hex(&Value::Array(nums[nums.len() - 4..].iter().map(|n| Value::from(*n)).collect())) {
                out.insert("color".into(), Value::from(hex));
            }
        }
        nums.clear();
    }
    if out.get("color").is_some_and(|v| v.is_null()) {
        out.remove("color");
    }
    Value::Object(out)
}

fn setd(m: &mut Map<String, Value>, k: &str, v: Value) {
    if !m.contains_key(k) {
        m.insert(k.to_string(), v);
    }
}

/// `parseCss(str)`.
pub fn parse_css(str_in: &Value) -> Value {
    let s = s_of(Some(str_in));
    let mut out = Map::new();
    for part in s.split(';') {
        let Some(i) = part.find(':') else { continue };
        let k = part[..i].trim().to_lowercase();
        let v = part[i + 1..].trim().to_string();
        match k.as_str() {
            "color" => {
                if let Some(c) = css_color(&v) {
                    out.insert("color".into(), Value::from(c));
                }
            }
            "font-size" => {
                if let Some(sz) = css_size(&v) {
                    out.insert("size".into(), Value::from(sz));
                }
            }
            "font-weight" => {
                out.insert("bold".into(), Value::Bool(is_match(re(r"bold|[6-9]00", false).as_ref(), &v.to_lowercase())));
            }
            "font-style" => {
                out.insert("italic".into(), Value::Bool(is_match(re(r"italic|oblique", false).as_ref(), &v.to_lowercase())));
            }
            "font-family" => {
                if let Some(f) = face_of_name(&v) {
                    out.insert("face".into(), Value::from(f));
                }
            }
            "font" => {
                let fam =
                    re(r"[\d.]+(pt|px|em)?(/[\d.]+)?", true).as_ref().map(|r| r.replace_all(&v, " ").to_string()).unwrap_or(v.clone());
                if let Some(f0) = face_of_name(&fam) {
                    out.insert("face".into(), Value::from(f0));
                }
                if is_match(re(r"\b(italic|oblique)\b", true).as_ref(), &v) {
                    out.insert("italic".into(), Value::Bool(true));
                }
                for w in v.split_whitespace() {
                    if is_match(re(r"^(bold|bolder|[6-9]00)$", true).as_ref(), w) {
                        out.insert("bold".into(), Value::Bool(true));
                    }
                    let sz = if is_match(re(r"^[\d.]+(pt|px|em)?(/.*)?$", true).as_ref(), w) {
                        css_size(w.split('/').next().unwrap_or(""))
                    } else {
                        None
                    };
                    if let Some(sz) = sz {
                        if !out.contains_key("size") {
                            out.insert("size".into(), Value::from(sz));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Value::Object(out)
}

/// `parseRC(xhtml)`: styles on body, p, span — first wins per property, inner first.
pub fn parse_rc(xhtml: &Value) -> Value {
    let s = s_of(Some(xhtml));
    let s: String = s.chars().take(200000).collect();
    let mut styles: Vec<(String, String)> = Vec::new();
    if let Some(re_rc) = re(r#"<(span|p|body)\b[^>]*?\sstyle\s*=\s*("([^"]*)"|'([^']*)')"#, true) {
        for m in re_rc.captures_iter(&s) {
            let tag = m.get(1).map(|x| x.as_str().to_lowercase()).unwrap_or_default();
            let st = m.get(3).or_else(|| m.get(4)).map(|x| x.as_str().to_string()).unwrap_or_default();
            styles.push((tag, st));
        }
    }
    let mut out = Map::new();
    for tag in ["span", "p", "body"] {
        for (t, st) in &styles {
            if t != tag {
                continue;
            }
            let cleaned = st.replace("&quot;", "\"").replace("&amp;", "&");
            let c = parse_css(&Value::from(cleaned));
            for k in ["color", "size", "bold", "italic", "face"] {
                if !out.contains_key(k) {
                    if let Some(v) = c.get(k) {
                        if !v.is_null() {
                            out.insert(k.to_string(), v.clone());
                        }
                    }
                }
            }
        }
    }
    Value::Object(out)
}

const WS: [u8; 6] = [0, 9, 10, 12, 13, 32];
const DELIM: [u8; 11] = [40, 41, 60, 62, 91, 93, 123, 125, 47, 37, 0];

fn is_ws(b: u8) -> bool {
    WS.contains(&b)
}
fn is_delim(b: u8) -> bool {
    b != 0 && DELIM.contains(&b)
}

#[derive(Clone, Debug)]
enum Tk {
    Num(f64),
    Name(String),
    Str,
    Open,
    Close,
    DictOpen,
    DictClose,
    Op(String),
}

fn tokens(b: &[u8]) -> Vec<Tk> {
    let mut out: Vec<Tk> = Vec::new();
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if is_ws(c) {
            i += 1;
            continue;
        }
        if c == 37 {
            while i < n && b[i] != 10 && b[i] != 13 {
                i += 1;
            }
            continue;
        }
        if c == 40 {
            let mut depth = 1i32;
            i += 1;
            while i < n && depth > 0 {
                if b[i] == 92 {
                    i += 2;
                } else {
                    if b[i] == 40 {
                        depth += 1;
                    } else if b[i] == 41 {
                        depth -= 1;
                    }
                    i += 1;
                }
            }
            out.push(Tk::Str);
            continue;
        }
        if c == 60 && i + 1 < n && b[i + 1] == 60 {
            i += 2;
            out.push(Tk::DictOpen);
            continue;
        }
        if c == 62 && i + 1 < n && b[i + 1] == 62 {
            i += 2;
            out.push(Tk::DictClose);
            continue;
        }
        if c == 60 {
            while i < n && b[i] != 62 {
                i += 1;
            }
            i += 1;
            out.push(Tk::Str);
            continue;
        }
        if c == 91 {
            i += 1;
            out.push(Tk::Open);
            continue;
        }
        if c == 93 {
            i += 1;
            out.push(Tk::Close);
            continue;
        }
        if c == 47 {
            i += 1;
            let start = i;
            while i < n && !is_ws(b[i]) && !is_delim(b[i]) {
                i += 1;
            }
            out.push(Tk::Name(String::from_utf8_lossy(&b[start..i.min(n)]).to_string()));
            continue;
        }
        let start = i;
        while i < n && !is_ws(b[i]) && !is_delim(b[i]) {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let w = String::from_utf8_lossy(&b[start..i]).to_string();
        if is_match(re(r"^[-+]?(\d+\.?\d*|\.\d+)$", false).as_ref(), &w) {
            if let Ok(x) = w.parse::<f64>() {
                out.push(Tk::Num(x));
            }
            continue;
        }
        if w == "BI" {
            while i < n && !(b[i] == 69 && i + 1 < n && b[i + 1] == 73 && (i + 2 >= n || is_ws(b[i + 2])) && i > 0 && is_ws(b[i - 1])) {
                i += 1;
            }
            i += 2;
            continue;
        }
        out.push(Tk::Op(w));
    }
    out
}

#[derive(Clone)]
pub struct State {
    color: String,
    size: f64,
    scale: f64,
    tm: f64,
    mode: f64,
    ncs: f64,
}

/// An xobject a form calls with Do: its bytes and its own lookup.
pub struct XObj {
    pub bytes: Vec<u8>,
    pub xobject: Option<Box<dyn Fn(&str) -> Option<XObj>>>,
}

fn hypot2(a: f64, b: f64) -> f64 {
    let h = (a * a + b * b).sqrt();
    if h != 0.0 { h } else { 1.0 }
}

/// The colour and size of the first visible text an appearance stream shows.
pub fn ap_text_look(bytes: &[u8], xobject: &dyn Fn(&str) -> Option<XObj>, depth: usize, start: Option<State>) -> Option<Value> {
    if bytes.is_empty() || depth > 4 {
        return None;
    }
    let mut st = start.unwrap_or(State { color: "#000000".into(), size: 0.0, scale: 1.0, tm: 1.0, mode: 0.0, ncs: 1.0 });
    let mut stack: Vec<State> = Vec::new();
    let mut args: Vec<Tk> = Vec::new();
    let mut array_depth: i32 = 0;
    for tk in tokens(bytes) {
        match &tk {
            Tk::Open => {
                array_depth += 1;
                args.push(tk);
                continue;
            }
            Tk::Close => {
                array_depth = (array_depth - 1).max(0);
                args.push(tk);
                continue;
            }
            Tk::DictOpen | Tk::DictClose => {
                args.push(tk);
                continue;
            }
            Tk::Op(_) if array_depth > 0 => {
                args.push(tk);
                continue;
            }
            Tk::Num(_) | Tk::Name(_) | Tk::Str => {
                args.push(tk);
                continue;
            }
            Tk::Op(op) => {
                let nums: Vec<f64> = args.iter().filter_map(|a| if let Tk::Num(x) = a { Some(*x) } else { None }).collect();
                let first_name =
                    || -> Option<String> { args.iter().find_map(|a| if let Tk::Name(n) = a { Some(n.clone()) } else { None }) };
                let has_name = args.iter().any(|a| matches!(a, Tk::Name(_)));
                let mut ret: Option<Value> = None;
                match op.as_str() {
                    "q" => stack.push(st.clone()),
                    "Q" => {
                        if let Some(prev) = stack.pop() {
                            st = prev;
                        }
                    }
                    "cm" => {
                        if nums.len() >= 6 {
                            st.scale *= hypot2(nums[0], nums[1]);
                        }
                    }
                    "BT" => st.tm = 1.0,
                    "Tm" => {
                        if nums.len() >= 6 {
                            st.tm = hypot2(nums[0], nums[1]);
                        }
                    }
                    "Tf" => {
                        if let Some(last) = nums.last() {
                            st.size = *last;
                        }
                    }
                    "Tr" => {
                        if let Some(last) = nums.last() {
                            st.mode = *last;
                        }
                    }
                    "rg" => {
                        if nums.len() >= 3 {
                            if let Some(c) = comps_hex(&Value::Array(nums[nums.len() - 3..].iter().map(|n| Value::from(*n)).collect())) {
                                st.color = c;
                            }
                        }
                    }
                    "g" => {
                        if !nums.is_empty() {
                            if let Some(c) = comps_hex(&Value::Array(vec![Value::from(*nums.last().unwrap_or(&0.0))])) {
                                st.color = c;
                            }
                        }
                    }
                    "k" => {
                        if nums.len() >= 4 {
                            if let Some(c) = comps_hex(&Value::Array(nums[nums.len() - 4..].iter().map(|n| Value::from(*n)).collect())) {
                                st.color = c;
                            }
                        }
                    }
                    "cs" => {
                        let nm = first_name().unwrap_or_default();
                        st.ncs = if nm == "DeviceRGB" || nm == "CalRGB" {
                            3.0
                        } else if nm == "DeviceCMYK" {
                            4.0
                        } else {
                            1.0
                        };
                    }
                    "sc" | "scn" => {
                        if !nums.is_empty() && !has_name {
                            let k = st.ncs.max(1.0) as usize;
                            let take = k.min(nums.len());
                            if let Some(c) = comps_hex(&Value::Array(nums[nums.len() - take..].iter().map(|n| Value::from(*n)).collect())) {
                                st.color = c;
                            }
                        }
                    }
                    "Do" => {
                        if let Some(nm) = first_name() {
                            if let Some(x) = xobject(&nm) {
                                let inner = x.xobject.as_ref().map(|f| f.as_ref());
                                let inner_fn: &dyn Fn(&str) -> Option<XObj> = match inner {
                                    Some(f) => f,
                                    None => &|_: &str| None,
                                };
                                if let Some(r) = ap_text_look(&x.bytes, inner_fn, depth + 1, Some(st.clone())) {
                                    ret = Some(r);
                                }
                            }
                        }
                    }
                    "Tj" | "TJ" | "'" | "\"" => {
                        if st.mode != 3.0 && st.mode != 7.0 {
                            let size = (st.size * st.tm * st.scale).abs();
                            let mut m = Map::new();
                            m.insert("color".into(), Value::from(st.color.clone()));
                            if let Some(sz) = ok_size(size) {
                                m.insert("size".into(), Value::from(cc_m3d::js::round(sz * 100.0) / 100.0));
                            }
                            ret = Some(Value::Object(m));
                        }
                    }
                    _ => {}
                }
                args.clear();
                if let Some(r) = ret {
                    return Some(r);
                }
                continue;
            }
        }
    }
    None
}

/// Text colour, size and weight of a FreeText annotation from its sources.
pub fn free_text_look(args: &Value) -> Value {
    let ap = args.get("ap").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let rc = parse_rc(args.get("rc").unwrap_or(&Value::from("")));
    let ds = parse_css(args.get("ds").unwrap_or(&Value::from("")));
    let da = parse_da(args.get("da").unwrap_or(&Value::from("")));
    let from = [ap, rc, ds, da];
    let pick = |k: &str| -> Option<Value> {
        for s in &from {
            if let Some(v) = s.get(k) {
                if !v.is_null() {
                    return Some(v.clone());
                }
            }
        }
        None
    };
    let color = pick("color").filter(|v| truthy(Some(v))).unwrap_or_else(|| Value::from("#000000"));
    let size = pick("size").filter(|v| v.as_f64().is_some_and(|x| x != 0.0) || truthy(Some(v))).unwrap_or_else(|| Value::from(12));
    let bold = pick("bold") == Some(Value::Bool(true));
    let italic = pick("italic") == Some(Value::Bool(true));
    let face = pick("face").filter(|v| truthy(Some(v))).unwrap_or_else(|| Value::from("helv"));
    json!({ "color": color, "size": size, "bold": bold, "italic": italic, "face": face })
}
