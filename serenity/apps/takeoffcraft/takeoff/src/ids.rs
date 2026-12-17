//! `history/ids.js` — ids that two editing sessions of one file do not both hand out (MarkupCraft 0.11 DC.27).
//!
//! Session tags: when a file opens, the session draws a random 32-bit tag T (1 ≤ T ≤ 2^32 − 2, not the tag of any number the
//! file already uses) and hands out T × 2^21 + 1, + 2, … A session that runs out of its 2^21 − 1 numbers draws a new tag
//! (`next_number`). A session that hands out nothing writes the file's own counter (`saved_counter`). Every normal Save
//! writes these ids and formatVersion FILE_IDS (3). Save for an older version (`narrow_ids`): a copy whose ids above the old
//! limit are numbered again, consecutive from the lowest free number, every reference in the file rewritten, formatVersion
//! left out.
//!
//!   open_block · next_number · take_number · saved_counter · drop_blocks · block_of
//!   id_number · max_of · tag_of · random_tag · id_numbers · narrow_ids

use crate::jv::num_str as num_to_string;
use serde_json::Value;

pub const TAG_SPAN: f64 = 2097152.0;
pub const TAG_MAX: f64 = 4294967294.0;
pub const FILE_IDS: f64 = 3.0;
pub const OLD_LIMIT: f64 = 2147483647.0;
pub const OLD_LIMIT_9: f64 = 999999999.0;
pub const TAKEOFF_LIMIT: f64 = 1e9;

/// The number at the end of an id ('m42' → 42, 'd7' → 7); 0 when there is none.
pub fn id_number(id: &str) -> f64 {
    let b = id.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == b.len() {
        return 0.0;
    }
    id[i..].parse::<f64>().unwrap_or(0.0)
}

/// The largest number of a list (0 when empty).
pub fn max_of(list: &[f64]) -> f64 {
    let mut m = 0.0;
    for n in list {
        if *n > m {
            m = *n;
        }
    }
    m
}

pub fn tag_of(n: f64) -> f64 {
    let v = if n.is_finite() { n } else { 0.0 };
    (v / TAG_SPAN).floor()
}

fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() || x == 0.0 {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    m as u32
}

/// A tag not in `used` (the tags of the numbers the file has), 1 … TAG_MAX. `rand` → a 32-bit integer.
pub fn random_tag(used: &[f64], rand: &mut dyn FnMut() -> f64) -> Result<f64, String> {
    for _ in 0..1000 {
        let t = f64::from(to_uint32(rand()));
        if t >= 1.0 && t <= TAG_MAX && !used.contains(&t) {
            return Ok(t);
        }
    }
    Err("no free id tag".to_string())
}

/// The block a session took for a counter: base (the file's counter), raised (the first number handed out),
/// tag, and the tags in use.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub base: f64,
    pub raised: f64,
    pub tag: f64,
    pub used: Vec<f64>,
}

/// A holder's blocks, by key (a document's session state).
#[derive(Debug, Clone, Default)]
pub struct IdBlocks {
    pub blocks: Vec<(String, Block)>,
}

fn block_of(h: &IdBlocks, key: &str) -> Option<Block> {
    h.blocks.iter().find(|(k, _)| k == key).map(|(_, b)| b.clone())
}

/// A file was opened: draw this session's tag. `counter` is the counter as the file left it, `used` the id numbers the
/// file has. `last`: the counter holds the last number handed out, not the next one. → the counter to use from now on.
pub fn open_block(
    holder: Option<&mut IdBlocks>,
    key: &str,
    counter: f64,
    used: &[f64],
    last: bool,
    rand: &mut dyn FnMut() -> f64,
) -> Result<f64, String> {
    let c = if counter.is_finite() && counter != 0.0 { counter } else { 0.0 };
    let mut tags = vec![0.0, tag_of(c), tag_of((c - 1.0).max(0.0))];
    for n in used {
        tags.push(tag_of(*n));
    }
    let tag = random_tag(&tags, rand)?;
    tags.push(tag);
    let first = tag * TAG_SPAN + 1.0;
    let raised = if last { first - 1.0 } else { first };
    if let Some(h) = holder {
        let b = Block { base: c, raised, tag, used: tags };
        match h.blocks.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = b,
            None => h.blocks.push((key.to_string(), b)),
        }
    }
    Ok(raised)
}

/// The number to hand out when the counter says `n` (the next number): `n` itself, or, when `n` is past the end of a tag's
/// numbers (a multiple of 2^21) or past 2^53, the first number of a new random tag.
pub fn next_number(n: f64, holder: Option<&mut IdBlocks>, key: &str, rand: &mut dyn FnMut() -> f64) -> Result<f64, String> {
    let n = if n.is_finite() && n != 0.0 { n } else { 1.0 };
    let safe = |x: f64| x.fract() == 0.0 && x.abs() <= 9007199254740991.0;
    if n < TAG_SPAN || (n % TAG_SPAN != 0.0 && safe(n + 1.0)) {
        return Ok(n);
    }
    let b = holder.as_deref().and_then(|h| block_of(h, key));
    let mut used: Vec<f64> = b.as_ref().map(|x| x.used.clone()).unwrap_or_else(|| vec![0.0]);
    used.push(tag_of(n));
    used.push(tag_of(n - 1.0));
    let tag = random_tag(&used, rand)?;
    used.push(tag);
    if let (Some(h), Some(mut b)) = (holder, b) {
        b.tag = tag;
        b.used = used;
        if let Some(slot) = h.blocks.iter_mut().find(|(k, _)| k == key) {
            slot.1 = b;
        } else {
            h.blocks.push((key.to_string(), b));
        }
    }
    Ok(tag * TAG_SPAN + 1.0)
}

/// The next id number from a state's counter `seq` (the next number): `'g' + take_number(seq)`.
pub fn take_number(seq: &mut f64, rand: &mut dyn FnMut() -> f64) -> Result<f64, String> {
    let n = next_number(if seq.is_finite() && *seq != 0.0 { *seq } else { 1.0 }, None, "", rand)?;
    *seq = n + 1.0;
    Ok(n)
}

/// The counter a file is written with: the file's own while this session has handed out nothing.
pub fn saved_counter(holder: Option<&IdBlocks>, key: &str, counter: f64) -> f64 {
    match holder.and_then(|h| block_of(h, key)) {
        Some(b) if counter == b.raised => b.base,
        _ => counter,
    }
}

/// Another file (or a new one) goes into the holder: its tags no longer apply.
pub fn drop_blocks(holder: &mut IdBlocks) {
    holder.blocks.clear();
}

pub fn block_of_key(holder: &IdBlocks, key: &str) -> Option<Block> {
    block_of(holder, key)
}

fn is_letter_sequence(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        i += 1;
    }
    let letters = i;
    if letters == 0 {
        return false;
    }
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    i == b.len() && i > letters
}

/// Every id number in a plain file: objects' string `id` like `m42` (and, `numeric`, integer ids).
pub fn id_numbers(obj: &Value, numeric: bool) -> Vec<f64> {
    fn walk(v: &Value, numeric: bool, out: &mut Vec<f64>) {
        match v {
            Value::Array(a) => {
                for x in a {
                    walk(x, numeric, out);
                }
            }
            Value::Object(o) => {
                if let Some(Value::String(id)) = o.get("id")
                    && is_letter_sequence(id)
                {
                    out.push(id_number(id));
                } else if numeric
                    && let Some(Value::Number(n)) = o.get("id")
                    && n.as_f64().is_some_and(|x| x.fract() == 0.0 && x > 0.0 && x.abs() <= 9007199254740991.0)
                {
                    out.push(n.as_f64().unwrap_or(0.0));
                }
                for (k, val) in o {
                    if k != "points" {
                        walk(val, numeric, out);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<f64> = Vec::new();
    walk(obj, numeric, &mut out);
    out
}

/// `narrowIds` result: the copy, the old → new map and the lowest free number.
pub struct Narrowed {
    pub obj: Value,
    pub map: Vec<(f64, f64)>,
    pub floor: f64,
}

fn replace_digit_runs(s: &str, map: &[(f64, f64)]) -> String {
    if crate::jv::len16(s) > 200_000 {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let mut j = start;
            while i - j >= 10 {
                let take = (i - j).min(16);
                let d = &s[j..j + take];
                let n: f64 = d.parse().unwrap_or(f64::NAN);
                match map.iter().find(|(old, _)| *old == n) {
                    Some((_, new)) => out.push_str(&num_to_string(*new)),
                    None => out.push_str(d),
                }
                j += take;
            }
            out.push_str(&s[j..i]);
        } else {
            let ch = s[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Save for an older version: a copy of `obj` whose id numbers above `limit` are numbered again from the lowest free
/// number (one above the highest number at or below the limit), in the order they come, and every reference rewritten:
/// each run of 10–16 digits in a string and, with `numeric`, every integer equal to one of those ids.
pub fn narrow_ids(obj: &Value, ids: Option<&[f64]>, limit: f64, numeric: bool) -> Result<Narrowed, String> {
    let src: Vec<f64> = match ids {
        Some(list) => list.to_vec(),
        None => id_numbers(obj, numeric),
    };
    let safe = |x: f64| x.fract() == 0.0 && x > 0.0 && x.abs() <= 9007199254740991.0;
    let mut all: Vec<f64> = Vec::new();
    for n in src {
        let n = if n.is_finite() { n } else { f64::NAN };
        if safe(n) && !all.contains(&n) {
            all.push(n);
        }
    }
    let mut big: Vec<f64> = all.iter().filter(|n| **n > limit).cloned().collect();
    big.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let floor = max_of(&all.iter().filter(|n| **n <= limit).cloned().collect::<Vec<_>>()) + 1.0;
    if floor + big.len() as f64 - 1.0 > limit {
        return Err(format!("the ids do not fit below {}", num_to_string(limit)));
    }
    let map: Vec<(f64, f64)> = big.iter().enumerate().map(|(i, n)| (*n, floor + i as f64)).collect();
    if map.is_empty() {
        return Ok(Narrowed { obj: obj.clone(), map, floor });
    }
    fn walk(v: &Value, numeric: bool, map: &[(f64, f64)]) -> Value {
        match v {
            Value::String(s) => Value::from(replace_digit_runs(s, map)),
            Value::Number(n) => {
                let x = n.as_f64().unwrap_or(f64::NAN);
                if numeric && let Some((_, new)) = map.iter().find(|(old, _)| *old == x) { Value::from(*new) } else { v.clone() }
            }
            Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, numeric, map)).collect()),
            Value::Object(o) => {
                let mut m = serde_json::Map::new();
                for (k, val) in o {
                    m.insert(replace_digit_runs(k, map), walk(val, numeric, map));
                }
                Value::Object(m)
            }
            _ => v.clone(),
        }
    }
    Ok(Narrowed { obj: walk(obj, numeric, &map), map, floor })
}
