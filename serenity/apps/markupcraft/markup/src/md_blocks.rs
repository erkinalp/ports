//! `report/md-blocks.js` — Markdown → the blocks doc-pdf draws (the shared copy of BimCraft's doc-template parser).
//! DOM-free.
//!
//!   inline(s)          **bold**, *italic* / _italic_, `code`, \ escapes → [{ s, b?, i?, code? }]
//!   plain_text(runs)   the text of the runs
//!   parse_markdown(md) → blocks: p (runs), h (level, runs), hr, table (head, align, rows), ul/ol (items), quote (runs)

use serde_json::{Map, Value, json};

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Inline Markdown: **bold**, *italic* / _italic_, `code`, \ escapes.
pub fn inline(s: &str) -> Vec<Value> {
    let ch: Vec<char> = s.chars().collect();
    let mut runs: Vec<Value> = Vec::new();
    let (mut b, mut i) = (false, false);
    let mut buf = String::new();
    fn flush(runs: &mut Vec<Value>, buf: &mut String, b: bool, i: bool) {
        if !buf.is_empty() {
            let mut m = Map::new();
            m.insert("s".into(), Value::from(std::mem::take(buf)));
            if b {
                m.insert("b".into(), Value::Bool(true));
            }
            if i {
                m.insert("i".into(), Value::Bool(true));
            }
            runs.push(Value::Object(m));
        }
    }
    let mut k = 0usize;
    while k < ch.len() {
        let c = ch[k];
        if c == '\\' && k + 1 < ch.len() && "\\*_`|#[]{}()+-.!>~".contains(ch[k + 1]) {
            buf.push(ch[k + 1]);
            k += 2;
            continue;
        }
        if c == '`' {
            if let Some(rel) = ch[k + 1..].iter().position(|x| *x == '`') {
                let e = k + 1 + rel;
                flush(&mut runs, &mut buf, b, i);
                let mut m = Map::new();
                m.insert("s".into(), Value::from(ch[k + 1..e].iter().collect::<String>()));
                m.insert("code".into(), Value::Bool(true));
                runs.push(Value::Object(m));
                k = e + 1;
                continue;
            }
        }
        if c == '*' && k + 1 < ch.len() && ch[k + 1] == '*' {
            flush(&mut runs, &mut buf, b, i);
            b = !b;
            k += 2;
            continue;
        }
        if c == '*' || (c == '_' && (k == 0 || !is_word(ch[k - 1]) || i)) {
            flush(&mut runs, &mut buf, b, i);
            i = !i;
            k += 1;
            continue;
        }
        buf.push(c);
        k += 1;
    }
    flush(&mut runs, &mut buf, b, i);
    runs
}

/// `plainText(runs)`: the text of the runs.
pub fn plain_text(runs: &[Value]) -> String {
    runs.iter().map(|r| r.get("s").and_then(Value::as_str).unwrap_or("")).collect()
}

/// Split a table line on | that is not escaped.
fn cells(line: &str) -> Vec<String> {
    let mut s = line.trim();
    if let Some(st) = s.strip_prefix('|') {
        s = st;
    }
    if s.ends_with('|') && !s.ends_with("\\|") {
        s = &s[..s.len() - 1];
    }
    let ch: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut k = 0usize;
    while k < ch.len() {
        if ch[k] == '\\' && k + 1 < ch.len() {
            cur.push(ch[k]);
            cur.push(ch[k + 1]);
            k += 2;
            continue;
        }
        if ch[k] == '|' {
            out.push(cur.trim().to_string());
            cur.clear();
            k += 1;
            continue;
        }
        cur.push(ch[k]);
        k += 1;
    }
    out.push(cur.trim().to_string());
    out
}

fn cell_sep(p: &str) -> bool {
    let mut c: Vec<char> = p.trim().chars().collect();
    if c.first() == Some(&':') {
        c.remove(0);
    }
    if c.last() == Some(&':') && !c.is_empty() {
        c.pop();
    }
    c.len() >= 3 && c.iter().all(|x| *x == '-')
}

/// `^\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?$`
fn is_sep(t: &str) -> bool {
    let mut s = t.trim();
    if let Some(st) = s.strip_prefix('|') {
        s = st;
    }
    if s.ends_with('|') {
        s = &s[..s.len() - 1];
    }
    let parts: Vec<&str> = s.split('|').collect();
    !parts.is_empty() && parts.iter().all(|p| cell_sep(p))
}

/// `^(#{1,4})\s+(.*)$` with the trailing `\s+#+\s*$` stripped.
fn heading(t: &str) -> Option<(usize, String)> {
    let ch: Vec<char> = t.chars().collect();
    let mut n = 0usize;
    while n < ch.len() && ch[n] == '#' {
        n += 1;
    }
    if n == 0 || n > 4 || n >= ch.len() || !ch[n].is_whitespace() {
        return None;
    }
    let mut i = n;
    while i < ch.len() && ch[i].is_whitespace() {
        i += 1;
    }
    let rest: Vec<char> = ch[i..].to_vec();
    // strip \s+#+\s*$ at the end
    let mut end = rest.len();
    let mut j = end;
    while j > 0 && rest[j - 1].is_whitespace() {
        j -= 1;
    }
    let mut h = j;
    while h > 0 && rest[h - 1] == '#' {
        h -= 1;
    }
    if h < j {
        let mut w = h;
        while w > 0 && rest[w - 1].is_whitespace() {
            w -= 1;
        }
        if w < h {
            end = w;
        }
    }
    Some((n, rest[..end].iter().collect()))
}

fn is_hr(t: &str) -> bool {
    let ch: Vec<char> = t.chars().collect();
    if ch.len() < 3 {
        return false;
    }
    let first = ch[0];
    matches!(first, '-' | '*' | '_') && ch.iter().all(|c| *c == first)
}

/// `^[-*+]\s+(.*)$` or `^\d+[.)]\s+(.*)$` → (ordered, rest).
fn list_item(t: &str) -> Option<(bool, String)> {
    let ch: Vec<char> = t.chars().collect();
    if ch.is_empty() {
        return None;
    }
    if matches!(ch[0], '-' | '*' | '+') {
        if ch.len() < 2 || !ch[1].is_whitespace() {
            return None;
        }
        let mut i = 1;
        while i < ch.len() && ch[i].is_whitespace() {
            i += 1;
        }
        return Some((false, ch[i..].iter().collect()));
    }
    if ch[0].is_ascii_digit() {
        let mut i = 0;
        while i < ch.len() && ch[i].is_ascii_digit() {
            i += 1;
        }
        if i < ch.len() && (ch[i] == '.' || ch[i] == ')') {
            i += 1;
            if i >= ch.len() || !ch[i].is_whitespace() {
                return None;
            }
            while i < ch.len() && ch[i].is_whitespace() {
                i += 1;
            }
            return Some((true, ch[i..].iter().collect()));
        }
    }
    None
}

fn quote(t: &str) -> Option<String> {
    let rest = t.strip_prefix('>')?;
    let mut ch = rest.chars();
    let first = ch.next();
    match first {
        Some(c) if c.is_whitespace() => Some(ch.as_str().to_string()),
        _ => Some(rest.to_string()),
    }
}

fn flush_para(blocks: &mut Vec<Value>, para: &mut Vec<String>) {
    if !para.is_empty() {
        let joined = para.join(" ");
        blocks.push(json!({ "t": "p", "runs": inline(&joined) }));
        para.clear();
    }
}

/// `parseMarkdown(md)`: the blocks doc-pdf draws.
pub fn parse_markdown(md: &str) -> Vec<Value> {
    let norm = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = norm.split('\n').map(str::to_string).collect();
    let mut blocks: Vec<Value> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut k = 0usize;
    while k < lines.len() {
        let line = lines[k].clone();
        let t = line.trim().to_string();
        if t.is_empty() {
            flush_para(&mut blocks, &mut para);
            k += 1;
            continue;
        }
        if let Some((level, rest)) = heading(&t) {
            flush_para(&mut blocks, &mut para);
            blocks.push(json!({ "t": "h", "level": level, "runs": inline(&rest) }));
            k += 1;
            continue;
        }
        if is_hr(&t) {
            flush_para(&mut blocks, &mut para);
            blocks.push(json!({ "t": "hr" }));
            k += 1;
            continue;
        }
        if t.starts_with('|') && k + 1 < lines.len() && is_sep(lines[k + 1].trim()) {
            flush_para(&mut blocks, &mut para);
            let head = cells(&t);
            let align: Vec<String> = cells(lines[k + 1].trim())
                .iter()
                .map(|c| {
                    if c.starts_with(':') && c.ends_with(':') && c.len() >= 3 && c[1..c.len() - 1].chars().all(|x| x == '-') {
                        "c".to_string()
                    } else if c.ends_with(':') {
                        "r".to_string()
                    } else {
                        "l".to_string()
                    }
                })
                .collect();
            let mut rows: Vec<Vec<String>> = Vec::new();
            k += 2;
            while k < lines.len() && lines[k].trim().starts_with('|') {
                rows.push(cells(lines[k].trim()));
                k += 1;
            }
            let n = head.len();
            let head_runs: Vec<Value> = head.iter().map(|h| Value::Array(inline(h))).collect();
            let al: Vec<Value> = (0..n).map(|j| Value::from(align.get(j).cloned().unwrap_or_else(|| "l".to_string()))).collect();
            let rows_v: Vec<Value> = rows
                .iter()
                .map(|r| Value::Array((0..n).map(|j| Value::Array(inline(r.get(j).map(String::as_str).unwrap_or("")))).collect()))
                .collect();
            blocks.push(json!({ "t": "table", "head": head_runs, "align": al, "rows": rows_v }));
            continue;
        }
        if let Some((ordered, rest)) = list_item(&t) {
            flush_para(&mut blocks, &mut para);
            let kind = if ordered { "ol" } else { "ul" };
            let runs = inline(&rest);
            let extend = blocks
                .last()
                .and_then(Value::as_object)
                .is_some_and(|o| o.get("t").and_then(Value::as_str) == Some(kind) && o.get("open").and_then(Value::as_bool) == Some(true));
            if extend {
                if let Some(last) = blocks.last_mut().and_then(Value::as_object_mut)
                    && let Some(items) = last.get_mut("items").and_then(Value::as_array_mut)
                {
                    items.push(Value::Array(runs));
                }
            } else {
                blocks.push(json!({ "t": kind, "items": [runs], "open": true }));
            }
            k += 1;
            continue;
        }
        if let Some(rest) = quote(&t) {
            flush_para(&mut blocks, &mut para);
            blocks.push(json!({ "t": "quote", "runs": inline(&rest) }));
            k += 1;
            continue;
        }
        // a continuation line of the open list item
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let open_last = blocks.last().and_then(Value::as_object).is_some_and(|o| {
            matches!(o.get("t").and_then(Value::as_str), Some("ul") | Some("ol")) && o.get("open").and_then(Value::as_bool) == Some(true)
        });
        if para.is_empty() && open_last && indent >= 2 {
            if let Some(last) = blocks.last_mut().and_then(Value::as_object_mut)
                && let Some(items) = last.get_mut("items").and_then(Value::as_array_mut)
                && let Some(item) = items.last_mut().and_then(Value::as_array_mut)
            {
                item.push(json!({ "s": " " }));
                item.extend(inline(&t));
            }
            k += 1;
            continue;
        }
        para.push(t);
        k += 1;
    }
    flush_para(&mut blocks, &mut para);
    for b in &mut blocks {
        if let Some(o) = b.as_object_mut() {
            o.remove("open");
        }
    }
    blocks
}
