//! ids/xml.js (cc-ids): a small non-validating XML 1.0 reader — elements, attributes, text, CDATA, comments,
//! processing instructions, character and the five predefined entity references; DOCTYPE skipped without expanding
//! entities; errors carry offset and message.

#![allow(clippy::indexing_slicing, clippy::too_many_lines, clippy::cast_possible_truncation)]

use serde_json::{Map, Value, json};

/// An XmlError: message and optional character offset.
#[derive(Clone, Debug, PartialEq)]
pub struct XmlError {
    pub message: String,
    pub offset: Option<usize>,
}
impl XmlError {
    fn new(m: &str, offset: usize) -> Self {
        XmlError { message: format!("{m} (at character {offset})"), offset: Some(offset) }
    }
    pub fn text(&self) -> String {
        self.message.clone()
    }
}
/// An XML element.
#[derive(Clone, Debug, Default)]
pub struct XmlEl {
    pub name: String,
    pub local: String,
    pub prefix: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlEl>,
    pub text: String,
}
impl XmlEl {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    /// Render as JSON: `{ name, local, prefix, attrs, children, text }`.
    pub fn to_json(&self) -> Value {
        let mut a = Map::new();
        for (k, v) in &self.attrs {
            a.insert(k.clone(), json!(v));
        }
        json!({
            "name": self.name, "local": self.local, "prefix": self.prefix, "attrs": Value::Object(a),
            "children": self.children.iter().map(XmlEl::to_json).collect::<Vec<_>>(), "text": self.text
        })
    }
}
/// `kids(el, local)`: the children with this local name.
pub fn kids<'a>(el: Option<&'a XmlEl>, local: &str) -> Vec<&'a XmlEl> {
    el.map(|e| e.children.iter().filter(|c| c.local == local).collect()).unwrap_or_default()
}
/// `kid(el, local)`: the first child with this local name.
pub fn kid<'a>(el: Option<&'a XmlEl>, local: &str) -> Option<&'a XmlEl> {
    el.and_then(|e| e.children.iter().find(|c| c.local == local))
}
fn is_name_start(c: char) -> bool {
    let u = c as u32;
    c.is_ascii_alphabetic() || c == '_' || c == ':' || (0x00c0..=0xffff).contains(&u)
}
fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || c == '-' || c == '.' || c == '\u{00b7}' || (0x00c0..=0xffff).contains(&(c as u32))
}
fn decode(s: &str, at: usize) -> Result<String, XmlError> {
    if !s.contains('&') {
        return Ok(s.to_string());
    }
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '&' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // find ';' then validate name/ref
        let mut j = i + 1;
        while j < chars.len() && chars[j] != ';' && chars[j] != '&' && chars[j] != '<' && !chars[j].is_whitespace() {
            j += 1;
        }
        if j >= chars.len() || chars[j] != ';' {
            return Err(XmlError::new("A bare \"&\" must be written &amp;", at));
        }
        let e: String = chars[i + 1..j].iter().collect();
        let refname = e.clone();
        let bad_ref = || XmlError { message: format!("Bad character reference &{refname}; (at character {at})"), offset: Some(at) };
        if e.starts_with('#') {
            let cp = if let Some(hexs) = e.strip_prefix("#x") {
                if hexs.is_empty() || !hexs.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(XmlError::new("A bare \"&\" must be written &amp;", at));
                }
                u32::from_str_radix(hexs, 16).ok().unwrap_or(0)
            } else {
                let dec = &e[1..];
                if dec.is_empty() || !dec.chars().all(|c| c.is_ascii_digit()) {
                    return Err(XmlError::new("A bare \"&\" must be written &amp;", at));
                }
                dec.parse::<u32>().unwrap_or(0)
            };
            if cp < 1 || cp > 0x10ffff {
                return Err(XmlError { message: format!("Bad character reference &{e}; (at character {at})"), offset: Some(at) });
            }
            match char::from_u32(cp) {
                Some(c) => out.push(c),
                None => return Err(bad_ref()),
            }
        } else if !e.is_empty() && e.chars().all(|c| c.is_ascii_alphabetic()) {
            match e.as_str() {
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "amp" => out.push('&'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ => return Err(XmlError { message: format!("Unknown entity &{e}; (at character {at})"), offset: Some(at) }),
            }
        } else {
            return Err(XmlError::new("A bare \"&\" must be written &amp;", at));
        }
        i = j + 1;
    }
    Ok(out)
}

/// `parseXml(text)` → the root element, or an XmlError.
pub fn parse_xml(text: &str) -> Result<XmlEl, XmlError> {
    let mut s: Vec<char> = text.chars().collect();
    if s.first() == Some(&'\u{feff}') {
        s.remove(0);
    }
    let n = s.len();
    let mut i = 0usize;
    let mut root: Option<XmlEl> = None;
    let mut stack: Vec<XmlEl> = Vec::new();
    let starts_with = |s: &[char], at: usize, pat: &str| -> bool {
        let p: Vec<char> = pat.chars().collect();
        at + p.len() <= s.len() && s[at..at + p.len()] == p[..]
    };
    let find_str = |s: &[char], from: usize, pat: &str| -> Option<usize> {
        let p: Vec<char> = pat.chars().collect();
        if p.is_empty() {
            return Some(from);
        }
        let mut k = from;
        while k + p.len() <= s.len() {
            if s[k..k + p.len()] == p[..] {
                return Some(k);
            }
            k += 1;
        }
        None
    };
    let read_name = |s: &[char], i: &mut usize| -> Result<String, XmlError> {
        let start = *i;
        if *i >= s.len() || !is_name_start(s[*i]) {
            return Err(XmlError::new("A name was expected", *i));
        }
        *i += 1;
        while *i < s.len() && is_name_char(s[*i]) {
            *i += 1;
        }
        Ok(s[start..*i].iter().collect())
    };
    let ws = |s: &[char], i: &mut usize| {
        while *i < s.len() && matches!(s[*i], ' ' | '\n' | '\r' | '\t') {
            *i += 1;
        }
    };
    while i < n {
        let lt = s[i..].iter().position(|c| *c == '<').map(|p| i + p);
        let end_chunk = lt.unwrap_or(n);
        let chunk: String = s[i..end_chunk].iter().collect();
        if !chunk.is_empty() {
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&decode(&chunk, i)?);
            } else if !chunk.trim().is_empty() {
                return Err(XmlError::new("Text outside the root element", i));
            }
        }
        let Some(lt) = lt else { break };
        i = lt;
        if starts_with(&s, i, "<!--") {
            let Some(e) = find_str(&s, i + 4, "-->") else { return Err(XmlError::new("A comment is not closed", i)) };
            i = e + 3;
            continue;
        }
        if starts_with(&s, i, "<?") {
            let Some(e) = find_str(&s, i + 2, "?>") else { return Err(XmlError::new("A processing instruction is not closed", i)) };
            i = e + 2;
            continue;
        }
        if starts_with(&s, i, "<![CDATA[") {
            let Some(e) = find_str(&s, i + 9, "]]>") else { return Err(XmlError::new("A CDATA section is not closed", i)) };
            if stack.is_empty() {
                return Err(XmlError::new("CDATA outside the root element", i));
            }
            let raw: String = s[i + 9..e].iter().collect();
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&raw);
            }
            i = e + 3;
            continue;
        }
        if starts_with(&s, i, "<!DOCTYPE") {
            let mut depth = 0i32;
            let mut j = i + 9;
            while j < n {
                match s[j] {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    '>' if depth <= 0 => break,
                    _ => {}
                }
                j += 1;
            }
            if root.is_some() || !stack.is_empty() {
                return Err(XmlError::new("A DOCTYPE must come before the root element", i));
            }
            i = j + 1;
            continue;
        }
        if i + 1 < n && s[i + 1] == '/' {
            i += 2;
            let nm = read_name(&s, &mut i)?;
            ws(&s, &mut i);
            if i >= n || s[i] != '>' {
                return Err(XmlError { message: format!("\">\" expected after </{nm} (at character {i})"), offset: Some(i) });
            }
            i += 1;
            let open = stack.pop();
            let ok = open.as_ref().map(|o| o.name == nm).unwrap_or(false);
            if !ok {
                let oname = open.as_ref().map(|o| o.name.clone()).unwrap_or_default();
                return Err(XmlError { message: format!("</{nm}> does not close <{oname}> (at character {i})"), offset: Some(i) });
            }
            if let Some(open) = open {
                if stack.is_empty() {
                    root = Some(open);
                } else if let Some(top) = stack.last_mut() {
                    if let Some(last) = top.children.last_mut() {
                        *last = open;
                    }
                }
            }
            continue;
        }
        i += 1;
        let tag = read_name(&s, &mut i)?;
        let k = tag.find(':');
        let (local, prefix) = match k {
            Some(p) => (&tag[p + 1..], &tag[..p]),
            None => (tag.as_str(), ""),
        };
        let mut el = XmlEl {
            name: tag.clone(),
            local: local.to_string(),
            prefix: prefix.to_string(),
            attrs: Vec::new(),
            children: Vec::new(),
            text: String::new(),
        };
        loop {
            ws(&s, &mut i);
            if i < n && (s[i] == '>' || (s[i] == '/' && i + 1 < n && s[i + 1] == '>')) {
                break;
            }
            if i >= n {
                return Err(XmlError { message: format!("The tag <{}> is not closed (at character {i})", el.name), offset: Some(i) });
            }
            let an = read_name(&s, &mut i)?;
            ws(&s, &mut i);
            if i >= n || s[i] != '=' {
                return Err(XmlError { message: format!("\"=\" expected after the attribute {an} (at character {i})"), offset: Some(i) });
            }
            i += 1;
            ws(&s, &mut i);
            let q = if i < n { s[i] } else { '\0' };
            if q != '"' && q != '\'' {
                return Err(XmlError { message: format!("A quoted value expected for {an} (at character {i})"), offset: Some(i) });
            }
            let Some(e_rel) = s[i + 1..].iter().position(|c| *c == q) else {
                return Err(XmlError { message: format!("The value of {an} is not closed (at character {i})"), offset: Some(i) });
            };
            let e = i + 1 + e_rel;
            let raw_str: String = s[i + 1..e].iter().collect();
            if raw_str.contains('<') {
                return Err(XmlError { message: format!("\"<\" in the value of {an} (at character {i})"), offset: Some(i) });
            }
            if el.attrs.iter().any(|(k, _)| *k == an) {
                return Err(XmlError { message: format!("The attribute {an} is given twice (at character {i})"), offset: Some(i) });
            }
            let mut norm = String::new();
            let mut rch = raw_str.chars().peekable();
            while let Some(c) = rch.next() {
                if c == '\r' {
                    if rch.peek() == Some(&'\n') {
                        rch.next();
                    }
                    norm.push(' ');
                } else if c == '\t' || c == '\n' {
                    norm.push(' ');
                } else {
                    norm.push(c);
                }
            }
            let val = decode(&norm, i)?;
            el.attrs.push((an, val));
            i = e + 1;
        }
        let self_close = i < n && s[i] == '/';
        i += if self_close { 2 } else { 1 };
        if stack.is_empty() {
            if root.is_some() {
                return Err(XmlError::new("Only one root element is allowed", i));
            }
            if self_close {
                root = Some(el);
            } else {
                stack.push(el);
            }
        } else {
            if let Some(top) = stack.last_mut() {
                top.children.push(el.clone());
            }
            if !self_close {
                stack.push(el);
            }
        }
    }
    if !stack.is_empty() {
        let nm = stack.last().map(|e| e.name.clone()).unwrap_or_default();
        return Err(XmlError { message: format!("<{nm}> is not closed (at character {n})"), offset: Some(n) });
    }
    match root {
        Some(r) => Ok(r),
        None => Err(XmlError::new("No root element", 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_oracle() {
        let x = parse_xml("<?xml version=\"1.0\"?><!-- c --><ids:ids xmlns:ids=\"http://x\" a=\"1\" b='x&amp;y'><ids:spec name=\"  A &lt; B \" ><![CDATA[raw<t>]]>text</ids:spec><empty/></ids:ids>").expect("xml");
        assert_eq!(x.name, "ids:ids");
        assert_eq!(x.local, "ids");
        assert_eq!(x.prefix, "ids");
        assert_eq!(x.attr("a"), Some("1"));
        assert_eq!(x.attr("b"), Some("x&y"));
        assert_eq!(x.attr("xmlns:ids"), Some("http://x"));
        assert_eq!(x.text, "");
        let ks = kids(Some(&x), "spec");
        assert_eq!(ks.len(), 1);
        assert_eq!(ks[0].name, "ids:spec");
        assert_eq!(ks[0].attr("name"), Some("  A < B "));
        assert_eq!(ks[0].text, "raw<t>text");
        assert_eq!(kid(Some(&x), "spec").map(|e| e.name.as_str()), Some("ids:spec"));
        assert!(kid(Some(&x), "nope").is_none());
        for (src, msg) in [
            ("<a>", "<a> is not closed (at character 3)"),
            ("<a></b>", "</b> does not close <a> (at character 7)"),
            ("hello", "Text outside the root element (at character 0)"),
            ("<a x=1/>", "A quoted value expected for x (at character 5)"),
            ("<a x=\"1\" x=\"2\"/>", "The attribute x is given twice (at character 11)"),
            ("<a>&bad;</a>", "Unknown entity &bad; (at character 3)"),
            ("<a>&#0;</a>", "Bad character reference &#0; (at character 3)"),
            ("<a>&</a>", "A bare \"&\" must be written &amp; (at character 3)"),
            ("text<a/>", "Text outside the root element (at character 0)"),
            ("<a/><b/>", "Only one root element is allowed (at character 8)"),
        ] {
            let err = parse_xml(src).err().map(|e| e.text()).unwrap_or_default();
            assert_eq!(err, msg, "{src}");
        }
        let _ = x.to_json();
    }
}
