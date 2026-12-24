//! family-script.js — families built by a script (MW.968; the JavaScript 0.16.0 `app/family-script.js`), the
//! comment-line declarations and the build stamp. The script itself is data in the family's recipe:
//! `{ script: { lang: 'lua' | 'python', text, builds? } }`. It declares its values and drag handles in comment lines
//! (`--` in Lua, `#` in Python), read here without running anything:
//!
//!   -- input width = 900 in 600..1500
//!   -- input shelves = 3 in 0..20 integer
//!   -- input style = "open" of open, closed
//!   -- input finish = "" material
//!   -- handle width at (width, 0, height / 2) along x
//!   -- connector supply pipe chw_supply at (0, depth / 2, 150) toward -x size 20 in "Supply"
//!
//! Ported here: the declaration parser (`parseDeclared`), `clampInput`, the build stamp (`stampOf`), the limits, and
//! (BIM-002) the Lua/Python preludes, `sourceFor` and the starter scripts. Still absent: the sealed-worker run
//! (`family-script-run.js`), which needs the scripting add-on.

use cc_cad::expr;
use regex::Regex;

use crate::js;

/// `SCRIPT_LANGS`
pub const SCRIPT_LANGS: [&str; 2] = ["lua", "python"];
/// `MAX_SCRIPT`
pub const MAX_SCRIPT: usize = 20000;
/// `MAX_BUILDS`
pub const MAX_BUILDS: usize = 200;
/// `MARK`
pub const MARK: &str = "@@family ";
/// family-script.js's own `KINDS` (the numeric input kinds)
const SCRIPT_KINDS: [&str; 5] = ["length", "angle", "number", "integer", "yesno"];
const MAX_CONNECTORS: usize = 24;

const NUM: &str = r"[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?";

fn lua_words() -> &'static [&'static str] {
    &[
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or",
        "repeat", "return", "then", "true", "until", "while", "as", "assert", "async", "await", "class", "continue", "def", "del",
        "except", "finally", "from", "global", "import", "is", "lambda", "nonlocal", "pass", "raise", "try", "with", "yield", "None",
        "True", "False", "json", "range", "len", "box", "extrude", "revolve", "sweep", "subtract", "union", "material", "part", "cc",
        "print", "math", "table", "string",
    ]
}

/// A declared value: a number or a word.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptVal {
    Num(f64),
    Str(String),
}

/// One declared input (`-- input key = value ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeclInput {
    pub key: String,
    pub kind: String,
    pub value: ScriptVal,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Option<Vec<String>>,
}

/// One declared drag handle (`-- handle key at (x, y, z) along axis`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeclHandle {
    pub input: String,
    pub at: [String; 3],
    pub axis: String,
    pub line: usize,
}

/// One declared connector (`-- connector id pipe|duct system at (x, y, z) toward ±x|y|z size expr`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeclConnector {
    pub id: String,
    pub domain: String,
    pub system: String,
    pub x: String,
    pub y: String,
    pub z: String,
    pub dir: String,
    pub size: String,
    pub flow: String,
    pub name: Option<String>,
}

/// What `parseDeclared` reads from a script.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Declared {
    pub inputs: Vec<DeclInput>,
    pub handles: Vec<DeclHandle>,
    pub connectors: Vec<DeclConnector>,
}

/// A declaration error (`{ ok: false, line, code, name }`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeclErr {
    pub line: usize,
    pub code: &'static str,
    pub name: String,
}

/// Split "a, b, c" at the commas outside brackets.
fn split_top(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut from = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(js::trim(&text[from..i]).to_string());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(js::trim(&text[from..]).to_string());
    out
}

fn bad(line_idx: usize, code: &'static str, name: &str) -> DeclErr {
    DeclErr { line: line_idx + 1, code, name: js::slice16(name, 40) }
}

/// `parseDeclared(text)` → the declared inputs, handles and connectors, or the first bad line.
pub fn parse_declared(text: &str) -> Result<Declared, DeclErr> {
    let mut inputs: Vec<DeclInput> = Vec::new();
    let mut handles: Vec<DeclHandle> = Vec::new();
    let mut connectors: Vec<DeclConnector> = Vec::new();
    let mut con_lines: Vec<usize> = Vec::new();
    let choice_re = Regex::new(r#"^(?:--|#)\s*input\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*"([^"\\]{0,60})"\s*(?:of\s+(.+?)|(material))\s*$"#)
        .expect("choice regex");
    let input_re = Regex::new(&format!(
        r"^(?:--|#)\s*input\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*({NUM}|true|false)(?:\s+in\s+({NUM})\s*\.\.\s*({NUM}))?(?:\s+([a-z]+))?\s*$"
    ))
    .expect("input regex");
    let handle_re = Regex::new(
        r"^(?:--|#)\s*handle\s+([A-Za-z_][A-Za-z0-9_]*)\s+at\s*\((.*)\)\s*along\s*\(?\s*([xyz]|1\s*,\s*0\s*,\s*0|0\s*,\s*1\s*,\s*0|0\s*,\s*0\s*,\s*1)\s*\)?\s*$",
    )
    .expect("handle regex");
    let con_name_re = Regex::new(r#"\s*"([^"\\]{0,60})"\s*$"#).expect("con name regex");
    let con_flow_re = Regex::new(r"\s+(in|out)$").expect("con flow regex");
    let connector_re = Regex::new(
        r#"^(?:--|#)\s*connector\s+([a-z][a-z0-9_-]{0,23})\s+(pipe|duct)\s+([a-z][a-z0-9_-]{0,23})\s+at\s*\(([^()]*(?:\([^()]*\)[^()]*){0,6})\)\s*toward\s+([+-][xyz])\s+size\s+(.{1,400})$"#,
    )
    .expect("connector regex");
    let line_re = Regex::new(r"\r?\n").expect("line regex");
    let lines: Vec<&str> = line_re.split(text).collect();
    for (i, raw) in lines.iter().enumerate() {
        let s = js::trim(raw);
        if s.starts_with("--") || s.starts_with('#') {
            let rest = cc_cad::js::trim_start(&s[if s.starts_with("--") { 2 } else { 1 }..]);
            let head: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if head == "input" {
                if let Some(c) = choice_re.captures(s) {
                    let key = c.get(1).map_or("", |m| m.as_str());
                    let value = c.get(2).map_or("", |m| m.as_str());
                    let list = c.get(3).map(|m| m.as_str());
                    let mat = c.get(4).is_some();
                    if !expr::name_ok(key) || expr::reserved(key) || lua_words().contains(&key) || inputs.iter().any(|p| p.key == key) {
                        return Err(bad(i, "name", key));
                    }
                    if mat {
                        inputs.push(DeclInput {
                            key: key.into(),
                            kind: "material".into(),
                            value: ScriptVal::Str(value.into()),
                            min: None,
                            max: None,
                            choices: None,
                        });
                    } else {
                        let choices: Vec<String> = list
                            .unwrap_or("")
                            .split(',')
                            .map(|x| js::trim(x).trim_matches('"').to_string())
                            .filter(|x| !x.is_empty())
                            .collect::<Vec<String>>()
                            .into_iter()
                            .map(|x| x.chars().take(60).collect::<String>())
                            .collect();
                        if choices.is_empty() || choices.len() > 40 {
                            return Err(bad(i, "choices", key));
                        }
                        let v = if choices.iter().any(|x| x == value) { value.to_string() } else { choices[0].clone() };
                        inputs.push(DeclInput {
                            key: key.into(),
                            kind: "text".into(),
                            value: ScriptVal::Str(v),
                            min: None,
                            max: None,
                            choices: Some(choices),
                        });
                    }
                    if inputs.len() > 40 {
                        return Err(bad(i, "toomany", ""));
                    }
                    continue;
                }
                let Some(m) = input_re.captures(s) else {
                    return Err(bad(i, "input", ""));
                };
                let key = m.get(1).map_or("", |x| x.as_str());
                let raw_v = m.get(2).map_or("", |x| x.as_str());
                let lo = m.get(3).map(|x| x.as_str());
                let hi = m.get(4).map(|x| x.as_str());
                let kind_word = m.get(5).map(|x| x.as_str());
                let kind = kind_word.unwrap_or(if raw_v == "true" || raw_v == "false" { "yesno" } else { "length" });
                if !SCRIPT_KINDS.contains(&kind) {
                    return Err(bad(i, "kind", kind));
                }
                if !expr::name_ok(key) || expr::reserved(key) || lua_words().contains(&key) || inputs.iter().any(|p| p.key == key) {
                    return Err(bad(i, "name", key));
                }
                let value = match raw_v {
                    "true" => 1.0,
                    "false" => 0.0,
                    _ => js::str_num(raw_v),
                };
                let mut min: Option<f64> = None;
                let mut max: Option<f64> = None;
                if let (Some(l), Some(h)) = (lo, hi) {
                    let l = js::str_num(l);
                    let h = js::str_num(h);
                    if !(l <= h) {
                        return Err(bad(i, "range", key));
                    }
                    min = Some(l);
                    max = Some(h);
                }
                let mut input = DeclInput { key: key.into(), kind: kind.into(), value: ScriptVal::Num(value), min, max, choices: None };
                let v = clamp_input(&input.kind, input.choices.as_deref(), &input.value, input.min, input.max, &input.value);
                input.value = v;
                inputs.push(input);
                if inputs.len() > 40 {
                    return Err(bad(i, "toomany", ""));
                }
            } else if head == "handle" {
                let Some(m) = handle_re.captures(s) else {
                    return Err(bad(i, "handle", ""));
                };
                let input = m.get(1).map_or("", |x| x.as_str());
                let at_raw = m.get(2).map_or("", |x| x.as_str());
                let ax = m.get(3).map_or("", |x| x.as_str());
                let at = split_top(at_raw);
                let bad_at = at.len() != 3
                    || at.iter().any(|x| {
                        x.is_empty() || js::len16(x) > 300 || {
                            // `!parse(x).ok`
                            expr::parse(x, None).is_err()
                        }
                    });
                if bad_at {
                    return Err(bad(i, "handle", input));
                }
                let axis = if ax == "x" || ax == "y" || ax == "z" {
                    ax.to_string()
                } else {
                    let clean: String = ax.chars().filter(|c| !c.is_whitespace()).collect();
                    let idx = clean.split(',').position(|x| x == "1").unwrap_or(0);
                    "xyz".chars().nth(idx).map_or_else(|| "x".to_string(), |c| c.to_string())
                };
                handles.push(DeclHandle { input: input.into(), at: [at[0].clone(), at[1].clone(), at[2].clone()], axis, line: i + 1 });
                if handles.len() > 20 {
                    return Err(bad(i, "toomany", ""));
                }
            } else if head == "connector" {
                let Some(m) = connector_re.captures(s) else {
                    return Err(bad(i, "connector", ""));
                };
                let id = m.get(1).map_or("", |x| x.as_str()).to_string();
                let domain = m.get(2).map_or("", |x| x.as_str()).to_string();
                let system = m.get(3).map_or("", |x| x.as_str()).to_string();
                let at_raw = m.get(4).map_or("", |x| x.as_str());
                let dir = m.get(5).map_or("", |x| x.as_str()).to_string();
                let mut tail = js::trim(m.get(6).map_or("", |x| x.as_str())).to_string();
                let mut name: Option<String> = None;
                if let Some(nm) = con_name_re.find(&tail) {
                    if let Some(cap) = con_name_re.captures(&tail) {
                        name = Some(js::trim(cap.get(1).map_or("", |x| x.as_str())).to_string());
                    }
                    tail = js::trim(&tail[..nm.start()]).to_string();
                }
                let mut flow = "in".to_string();
                if let Some(fm) = con_flow_re.find(&tail) {
                    if let Some(cap) = con_flow_re.captures(&tail) {
                        flow = cap.get(1).map_or("in", |x| x.as_str()).to_string();
                    }
                    tail = js::trim(&tail[..fm.start()]).to_string();
                }
                let at = split_top(at_raw);
                let bad_con = at.len() != 3
                    || at.iter().any(|x| x.is_empty() || js::len16(x) > 300 || expr::parse(x, None).is_err())
                    || tail.is_empty()
                    || js::len16(&tail) > 300
                    || expr::parse(&tail, None).is_err();
                if bad_con {
                    return Err(bad(i, "connector", &id));
                }
                if connectors.iter().any(|c| c.id == id) {
                    return Err(bad(i, "name", &id));
                }
                connectors.push(DeclConnector {
                    id: id.clone(),
                    domain,
                    system,
                    x: at[0].clone(),
                    y: at[1].clone(),
                    z: at[2].clone(),
                    dir,
                    size: tail,
                    flow,
                    name,
                });
                con_lines.push(i + 1);
                if connectors.len() > MAX_CONNECTORS {
                    return Err(bad(i, "toomany", ""));
                }
            }
        }
    }
    let numeric: Vec<&str> = inputs.iter().filter(|p| p.kind != "text" && p.kind != "material").map(|q| q.key.as_str()).collect();
    for h in &handles {
        let p = inputs.iter().find(|x| x.key == h.input);
        if p.is_none() || p.is_some_and(|x| x.kind == "yesno") || !numeric.contains(&h.input.as_str()) {
            return Err(bad(h.line - 1, "handleinput", &h.input));
        }
        for x in &h.at {
            if expr::parse(x, Some(&numeric.iter().map(|s| (*s).to_string()).collect::<Vec<String>>())).is_err() {
                return Err(bad(h.line - 1, "handle", &h.input));
            }
        }
    }
    for (k, c) in connectors.iter().enumerate() {
        let names: Vec<String> = numeric.iter().map(|s| (*s).to_string()).collect();
        for x in [&c.x, &c.y, &c.z, &c.size] {
            if expr::parse(x, Some(&names)).is_err() {
                return Err(bad(con_lines[k] - 1, "connector", &c.id));
            }
        }
    }
    Ok(Declared { inputs, handles, connectors })
}

/// `clampInput(p, v)`: a value held inside its declared range (whole for an integer).
pub fn clamp_input(
    kind: &str,
    choices: Option<&[String]>,
    p_value: &ScriptVal,
    min: Option<f64>,
    max: Option<f64>,
    v: &ScriptVal,
) -> ScriptVal {
    let as_js_string = |x: &ScriptVal| match x {
        ScriptVal::Str(s) => s.clone(),
        ScriptVal::Num(n) => js::num_str(*n),
    };
    if kind == "material" {
        return ScriptVal::Str(as_js_string(v));
    }
    if let Some(ch) = choices {
        if let ScriptVal::Str(s) = v
            && ch.iter().any(|c| c == s)
        {
            return v.clone();
        }
        return p_value.clone();
    }
    let num_of = |x: &ScriptVal| match x {
        ScriptVal::Num(n) => *n,
        ScriptVal::Str(s) => js::str_num(s),
    };
    let mut x = num_of(v);
    if !x.is_finite() {
        let pv = num_of(p_value);
        x = if pv == 0.0 || pv.is_nan() { 0.0 } else { pv };
    }
    if kind == "integer" {
        x = js::round(x);
    }
    if kind == "yesno" {
        return ScriptVal::Num(if x != 0.0 && !x.is_nan() { 1.0 } else { 0.0 });
    }
    if let Some(m) = min
        && m.is_finite()
    {
        x = js::max(m, x);
    }
    if let Some(m) = max
        && m.is_finite()
    {
        x = js::min(m, x);
    }
    ScriptVal::Num(x)
}

fn base36(mut n: u64) -> String {
    const DIG: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out: Vec<u8> = Vec::new();
    while n > 0 {
        out.push(DIG[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// A floating `n.toString(36)` for a whole non-negative value.
fn to_base36_f64(n: f64) -> String {
    base36(n as u64)
}

/// `stampOf(text, values)`: a short stamp of the script and its input values (to 0.001).
pub fn stamp_of(text: &str, values: &[(String, ScriptVal)]) -> String {
    let mut entries: Vec<&(String, ScriptVal)> = values.iter().collect();
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let rendered: Vec<String> = entries
        .iter()
        .map(|(k, v)| {
            let val = match v {
                ScriptVal::Str(s) => json_str(s),
                ScriptVal::Num(x) => {
                    let r = js::round(*x * 1000.0) / 1000.0;
                    js::num_str(r + 0.0)
                }
            };
            format!("{k}={val}")
        })
        .collect();
    let src = format!("{text}\u{0}{}", rendered.join(";"));
    let units: Vec<u16> = src.encode_utf16().collect();
    let mut a: u32 = 0xdead_beef;
    let mut b: u32 = 0x41c6_ce57;
    for c in &units {
        a = (a ^ u32::from(*c)).wrapping_mul(2_654_435_761);
        b = (b ^ u32::from(*c)).wrapping_mul(1_597_334_677);
    }
    let a1 = (a ^ (a >> 16)).wrapping_mul(2_246_822_507) ^ (b ^ (b >> 13)).wrapping_mul(3_266_489_909);
    let b1 = (b ^ (b >> 16)).wrapping_mul(2_246_822_507) ^ (a1 ^ (a1 >> 13)).wrapping_mul(3_266_489_909);
    let num = 4_294_967_296.0 * f64::from(b1 & 0x1f_ffff) + f64::from(a1);
    format!("s{}-{}", to_base36_f64(num), base36(units.len() as u64))
}

/// `JSON.stringify(s)` for a string.
fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub const PRELUDE: &str = r####"
local __F = { solids = {}, booleans = {}, parts = {} }
local __style, __n = 'solid', 0
local __print = print
local function __id(p) __n = __n + 1 if __n > 700 then error('too many solids', 3) end return p .. __n end
local function __num(v, what)
  if type(v) ~= 'number' or v ~= v or v > 1e7 or v < -1e7 then error(what .. ' must be a number', 3) end
  return v
end
local function __pts(list, dim, what, min)
  if type(list) ~= 'table' or #list < min then error(what .. ' needs at least ' .. min .. ' points', 3) end
  local out = {}
  for i, p in ipairs(list) do
    if type(p) ~= 'table' then error(what .. ': point ' .. i .. ' must be a table', 3) end
    local q = {}
    for k = 1, dim do q[k] = __num(p[k], what .. ' point ' .. i) end
    if dim == 2 and p[3] ~= nil then q[3] = __num(p[3], what .. ' bulge ' .. i) end
    out[i] = q
  end
  return out
end
local function __add(s) s.id = __id('s') s.style = __style if __material then s.material = __material end __F.solids[#__F.solids + 1] = s return s.id end
function material(name)
  if type(name) ~= 'string' then error('material takes a name, like material("wood")', 2) end
  local styles = { frame = 1, leaf = 1, glass = 1, garage = 1, wood = 1, metal = 1, stone = 1, solid = 1, ceramic = 1 }
  if styles[name] then __style, __material = name, nil else __style, __material = 'solid', name end
end
function box(x0, y0, z0, x1, y1, z1)
  return __add{ op = 'box', x0 = __num(x0, 'box x0'), y0 = __num(y0, 'box y0'), z0 = __num(z0, 'box z0'), x1 = __num(x1, 'box x1'), y1 = __num(y1, 'box y1'), z1 = __num(z1, 'box z1') }
end
function extrude(plane, at, profile, depth)
  if plane ~= 'xy' and plane ~= 'xz' and plane ~= 'yz' then error('extrude: the plane is "xy", "xz" or "yz"', 2) end
  return __add{ op = 'extrude', plane = plane, at = __num(at, 'extrude at'), profile = __pts(profile, 2, 'extrude profile', 3), depth = __num(depth, 'extrude depth') }
end
function revolve(plane, at, profile, axis, angle)
  if plane ~= 'xy' and plane ~= 'xz' and plane ~= 'yz' then error('revolve: the plane is "xy", "xz" or "yz"', 2) end
  if type(axis) ~= 'table' then error('revolve: the axis is { u0, v0, u1, v1 }', 2) end
  return __add{ op = 'revolve', plane = plane, at = __num(at, 'revolve at'), profile = __pts(profile, 2, 'revolve profile', 3),
    axis = { __num(axis[1], 'axis'), __num(axis[2], 'axis'), __num(axis[3], 'axis'), __num(axis[4], 'axis') }, angle = __num(angle or 360, 'revolve angle') }
end
function sweep(path, radius) return __add{ op = 'sweep', path = __pts(path, 3, 'sweep path', 2), radius = __num(radius, 'sweep radius') } end
local function __bool(op, a, b)
  if type(a) ~= 'string' or type(b) ~= 'string' then error('give two solids (what box, extrude ... returned)', 3) end
  local id = __id('b')
  __F.booleans[#__F.booleans + 1] = { id = id, op = op, a = a, b = b }
  return id
end
function subtract(a, b) return __bool('difference', a, b) end
function union(a, b) return __bool('union', a, b) end
function part(family, x, y, z, rot, values)
  if type(family) ~= 'string' then error('part takes a family key', 2) end
  local id = __id('p')
  local v = {}
  for k, x2 in pairs(values or {}) do v[tostring(k)] = __num(x2, 'part value') end
  __F.parts[#__F.parts + 1] = { id = id, family = family, at = { __num(x or 0, 'part x'), __num(y or 0, 'part y'), __num(z or 0, 'part z') }, rot = __num(rot or 0, 'part turn'), values = next(v) and v or nil }
  return id
end
local function __json(v)
  local t = type(v)
  if t == 'number' then return (string.format('%.17g', v)) end
  if t == 'string' then return '"' .. v:gsub('[%c\\"]', function(c) return string.format('\\u%04x', c:byte()) end) .. '"' end
  if t == 'boolean' then return tostring(v) end
  local out = {}
  if #v > 0 or next(v) == nil then
    for i = 1, #v do out[i] = __json(v[i]) end
    return '[' .. table.concat(out, ',') .. ']'
  end
  for k, x in pairs(v) do out[#out + 1] = __json(tostring(k)) .. ':' .. __json(x) end
  return '{' .. table.concat(out, ',') .. '}'
end
"####;

pub const PY_PRELUDE: &str = r####"
import json as __json
__F = {'solids': [], 'booleans': [], 'parts': []}
__S = {'style': 'solid', 'material': None, 'n': 0}
def __id(p):
    __S['n'] += 1
    if __S['n'] > 700: raise ValueError('too many solids')
    return p + str(__S['n'])
def __num(v, what):
    if isinstance(v, bool) or not isinstance(v, (int, float)) or not -1e7 <= v <= 1e7: raise TypeError(what + ' must be a number')
    return v
def __pts(items, dim, what, low):
    if not isinstance(items, (list, tuple)) or len(items) < low: raise ValueError(what + ' needs at least ' + str(low) + ' points')
    return [[__num(x, what) for x in list(p)[:dim + (1 if dim == 2 else 0)]] for p in items]
def __add(s):
    s['id'] = __id('s'); s['style'] = __S['style']
    if __S['material']: s['material'] = __S['material']
    __F['solids'].append(s); return s['id']
def material(name):
    if not name: return
    if name in ('frame', 'leaf', 'glass', 'garage', 'wood', 'metal', 'stone', 'solid', 'ceramic'): __S['style'], __S['material'] = name, None
    else: __S['style'], __S['material'] = 'solid', str(name)
def box(x0, y0, z0, x1, y1, z1):
    v = [__num(a, 'box') for a in (x0, y0, z0, x1, y1, z1)]
    return __add(dict(zip(('x0', 'y0', 'z0', 'x1', 'y1', 'z1'), v), op='box'))
def __plane(plane):
    if plane not in ('xy', 'xz', 'yz'): raise ValueError('the plane is "xy", "xz" or "yz"')
    return plane
def extrude(plane, at, profile, depth):
    return __add({'op': 'extrude', 'plane': __plane(plane), 'at': __num(at, 'extrude at'), 'profile': __pts(profile, 2, 'extrude profile', 3), 'depth': __num(depth, 'extrude depth')})
def revolve(plane, at, profile, axis, angle=360):
    return __add({'op': 'revolve', 'plane': __plane(plane), 'at': __num(at, 'revolve at'), 'profile': __pts(profile, 2, 'revolve profile', 3), 'axis': [__num(a, 'axis') for a in axis], 'angle': __num(angle, 'revolve angle')})
def sweep(path, radius):
    return __add({'op': 'sweep', 'path': __pts(path, 3, 'sweep path', 2), 'radius': __num(radius, 'sweep radius')})
def __bool(op, a, b):
    if not isinstance(a, str) or not isinstance(b, str): raise TypeError('give two solids (what box, extrude ... returned)')
    i = __id('b'); __F['booleans'].append({'id': i, 'op': op, 'a': a, 'b': b}); return i
def subtract(a, b): return __bool('difference', a, b)
def union(a, b): return __bool('union', a, b)
def part(family, x=0, y=0, z=0, rot=0, values=None):
    i = __id('p'); p = {'id': i, 'family': str(family), 'at': [__num(x, 'part x'), __num(y, 'part y'), __num(z, 'part z')], 'rot': __num(rot, 'part turn')}
    if values: p['values'] = {str(k): __num(v, 'part value') for k, v in values.items()}
    __F['parts'].append(p); return i
"####;

pub const STARTER_SCRIPT: &str = r####"-- input width = 900 in 600..1500
-- input depth = 300 in 200..600
-- input shelves = 3 in 1..12 integer
-- handle width at (width, 0, 900) along x

local height, t = 1800, 18
material("wood")
box(0, 0, 0, t, depth, height)                      -- left side
box(width - t, 0, 0, width, depth, height)          -- right side
box(t, 0, 0, width - t, depth, t)                   -- bottom
box(t, 0, height - t, width - t, depth, height)     -- top
for i = 1, shelves do
  local z = i * (height - t) / (shelves + 1)
  box(t, 0, z, width - t, depth, z + t)
end
"####;

pub const STARTER_SCRIPT_PY: &str = r####"# input width = 900 in 600..1500
# input depth = 300 in 200..600
# input shelves = 3 in 1..12 integer
# handle width at (width, 0, 900) along x

height, t = 1800, 18
material("wood")
box(0, 0, 0, t, depth, height)                      # left side
box(width - t, 0, 0, width, depth, height)          # right side
box(t, 0, 0, width - t, depth, t)                   # bottom
box(t, 0, height - t, width - t, depth, height)     # top
for i in range(1, shelves + 1):
    z = i * (height - t) / (shelves + 1)
    box(t, 0, z, width - t, depth, z + t)
"####;

/// What `sourceFor` gives: the source the sealed worker runs, and the line offset that makes an error name the
/// script's own line.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub source: String,
    pub offset: i64,
}

fn js_truthy(v: Option<&serde_json::Value>) -> bool {
    match v {
        None | Some(serde_json::Value::Null) => false,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(serde_json::Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn js_string(v: Option<&serde_json::Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(serde_json::Value::Null) => "null".into(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        Some(serde_json::Value::Number(n)) => js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(a)) => {
            a.iter().map(|x| if x.is_null() { String::new() } else { js_string(Some(x)) }).collect::<Vec<_>>().join(",")
        }
        Some(serde_json::Value::Object(_)) => "[object Object]".into(),
    }
}

/// `Number(v)` for a JSON value.
fn js_number(v: Option<&serde_json::Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(serde_json::Value::Null) => 0.0,
        Some(serde_json::Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(serde_json::Value::String(s)) => js::str_num(s),
        Some(serde_json::Value::Array(a)) => match a.as_slice() {
            [] => 0.0,
            [x] => js::str_num(&js_string(Some(x))),
            _ => f64::NAN,
        },
        Some(serde_json::Value::Object(_)) => f64::NAN,
    }
}

/// `sourceFor(text, inputs, values, lang = 'lua')`: the solid tools, then each input as a global on one line, then
/// the script, then the result on one line.
pub fn source_for(text: &str, inputs: &[DeclInput], values: &serde_json::Map<String, serde_json::Value>, lang: &str) -> Source {
    let py = lang == "python";
    let lit = |p: &DeclInput| -> String {
        let v = values.get(&p.key);
        if p.kind == "yesno" {
            let t = js_truthy(v);
            return if py {
                if t { "True".into() } else { "False".into() }
            } else if t {
                "true".into()
            } else {
                "false".into()
            };
        }
        if p.kind == "text" || p.kind == "material" {
            let s = match v {
                None | Some(serde_json::Value::Null) => String::new(),
                Some(x) => js_string(Some(x)),
            };
            return json_str(&s);
        }
        js::num_str(js_number(v))
    };
    let globals = inputs.iter().map(|p| format!("{} = {}", p.key, lit(p))).collect::<Vec<_>>().join(if py { "; " } else { " " });
    let head = format!(
        "{}
{}
",
        if py { PY_PRELUDE.trim() } else { PRELUDE.trim() },
        globals
    );
    let tail = if py {
        format!("\nprint({} + __json.dumps(__F))\n", json_str(MARK))
    } else {
        format!("\n__print({} .. __json(__F))\n", json_str(MARK))
    };
    let offset = -(head.matches('\n').count() as i64);
    Source { source: format!("{head}{text}{tail}"), offset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_from_the_starter_script() {
        // Node oracle: parseDeclared on family-script.js's STARTER_SCRIPT at bimcraft-v0.16.0.
        let text = "-- input width = 900 in 600..1500\n-- input depth = 300 in 200..600\n-- input shelves = 3 in 1..12 integer\n-- handle width at (width, 0, 900) along x\n";
        let d = parse_declared(text).unwrap();
        assert_eq!(d.inputs.len(), 3);
        assert_eq!(
            d.inputs[0],
            DeclInput {
                key: "width".into(),
                kind: "length".into(),
                value: ScriptVal::Num(900.0),
                min: Some(600.0),
                max: Some(1500.0),
                choices: None
            }
        );
        assert_eq!(d.inputs[2].kind, "integer");
        assert_eq!(
            d.handles,
            [DeclHandle { input: "width".into(), at: ["width".into(), "0".into(), "900".into()], axis: "x".into(), line: 4 }]
        );
        assert!(d.connectors.is_empty());
    }

    #[test]
    fn choices_connectors_and_errors() {
        // Node oracle: family-script.js parseDeclared / clampInput / stampOf.
        let text = r#"# input width = 100
# input depth = 300
# input style = "open" of open, closed
# input finish = "" material
# input flag = true
# connector supply pipe chw_supply at (0, depth / 2, 150) toward -x size 20 in "Supply"
# connector drain duct d1 at (0, 0, 0) toward +z size width + 10 out
-- handle width at (1, 0, 0) along 0, 1, 0
"#;
        let d = parse_declared(text).unwrap();
        assert_eq!(d.inputs[0].value, ScriptVal::Num(100.0));
        assert_eq!(d.inputs[1].value, ScriptVal::Num(300.0));
        assert_eq!((d.inputs[1].kind.as_str(), d.inputs[1].choices.is_none()), ("length", true));
        assert_eq!(d.inputs[2].choices, Some(vec!["open".into(), "closed".into()]));
        assert_eq!(d.inputs[2].value, ScriptVal::Str("open".into()));
        assert_eq!(d.inputs[3].kind, "material");
        assert_eq!(d.inputs[4].kind, "yesno");
        assert_eq!(d.inputs[4].value, ScriptVal::Num(1.0));
        assert_eq!(d.connectors.len(), 2);
        assert_eq!(d.connectors[0].name.as_deref(), Some("Supply"));
        assert_eq!((d.connectors[0].flow.as_str(), d.connectors[0].size.as_str()), ("in", "20"));
        assert_eq!((d.connectors[1].flow.as_str(), d.connectors[1].size.as_str()), ("out", "width + 10"));
        // the handle names `width`, which this script never declares
        assert_eq!(
            parse_declared("-- input a = 1\n-- handle b at (1, 0, 0) along x\n").unwrap_err(),
            DeclErr { line: 2, code: "handleinput", name: "b".into() }
        );
        assert_eq!(parse_declared("-- input x = 1\n-- input x = 2\n").unwrap_err(), DeclErr { line: 2, code: "name", name: "x".into() });
        assert_eq!(parse_declared("-- input pi = 1\n").unwrap_err(), DeclErr { line: 1, code: "name", name: "pi".into() });
        assert_eq!(parse_declared("-- input a = 5 in 9..1\n").unwrap_err(), DeclErr { line: 1, code: "range", name: "a".into() });
        assert_eq!(parse_declared("-- input a = 5 thing\n").unwrap_err(), DeclErr { line: 1, code: "kind", name: "thing".into() });
        assert_eq!(parse_declared("-- input a = oops\n").unwrap_err(), DeclErr { line: 1, code: "input", name: "".into() });
        assert_eq!(parse_declared("-- handle a at (1, 0, 0) along w\n").unwrap_err(), DeclErr { line: 1, code: "handle", name: "".into() });
        assert_eq!(parse_declared("-- input a = 1\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n-- handle a at (1, 0, 0) along x\n").unwrap_err().code, "toomany");
        // clampInput
        let num = |x: f64| ScriptVal::Num(x);
        let s = |x: &str| ScriptVal::Str(x.into());
        assert_eq!(clamp_input("length", None, &num(900.0), Some(600.0), Some(1500.0), &num(100.0)), num(600.0));
        assert_eq!(clamp_input("length", None, &num(900.0), Some(600.0), Some(1500.0), &num(2000.0)), num(1500.0));
        assert_eq!(clamp_input("integer", None, &num(3.0), Some(1.0), Some(12.0), &num(3.6)), num(4.0));
        assert_eq!(clamp_input("yesno", None, &num(0.0), None, None, &num(2.0)), num(1.0));
        assert_eq!(clamp_input("yesno", None, &num(1.0), None, None, &num(0.0)), num(0.0));
        assert_eq!(clamp_input("length", None, &num(500.0), None, None, &s("nope")), num(500.0));
        assert_eq!(clamp_input("material", None, &s(""), None, None, &num(5.0)), s("5"));
        let ch = vec!["open".to_string(), "closed".to_string()];
        assert_eq!(clamp_input("text", Some(&ch), &s("open"), None, None, &s("closed")), s("closed"));
        assert_eq!(clamp_input("text", Some(&ch), &s("open"), None, None, &s("nope")), s("open"));
        // stampOf
        let vals = vec![("width".to_string(), num(900.0)), ("shelves".to_string(), num(3.0))];
        let st = stamp_of(
            "-- input width = 900 in 600..1500\n-- input depth = 300 in 200..600\n-- input shelves = 3 in 1..12 integer\n-- handle width at (width, 0, 900) along x\n\nlocal height, t = 1800, 18\n",
            &vals,
        );
        assert!(st.starts_with('s') && st.contains('-'), "{st}");
        assert_eq!(stamp_of("abc", &[]), stamp_of("abc", &[]));
        assert_ne!(stamp_of("abc", &[]), stamp_of("abd", &[]));
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use serde_json::Value as J;

    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
            _ => false,
        }
    }

    fn decl_from_json(v: &J) -> DeclInput {
        let value = match &v["value"] {
            J::Number(n) => ScriptVal::Num(n.as_f64().unwrap_or(0.0)),
            J::String(s) => ScriptVal::Str(s.clone()),
            _ => ScriptVal::Num(0.0),
        };
        DeclInput {
            key: v["key"].as_str().unwrap().to_string(),
            kind: v["kind"].as_str().unwrap().to_string(),
            value,
            min: v.get("min").and_then(J::as_f64),
            max: v.get("max").and_then(J::as_f64),
            choices: v.get("choices").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
        }
    }

    #[test]
    fn source_for_matches_the_js_oracle() {
        let o: J = serde_json::from_str(include_str!("family_write_oracle.json")).expect("oracle");
        for c in o["source"].as_array().unwrap() {
            let inputs: Vec<DeclInput> = c["inputs"].as_array().unwrap().iter().map(decl_from_json).collect();
            let values = c["values"].as_object().unwrap().clone();
            let got = source_for(c["text"].as_str().unwrap(), &inputs, &values, c["lang"].as_str().unwrap());
            assert_eq!(J::String(got.source.clone()), c["source"], "source {:?}", c["name"]);
            assert_eq!(got.offset, c["offset"].as_i64().unwrap(), "offset {:?}", c["name"]);
            // the generated text is the prelude, the input globals, the script and the result line
            let src = &got.source;
            assert!(src.contains(&format!("{} = ", inputs[0].key)), "{:?}", c["name"]);
            assert!(src.ends_with("__json(__F))\n") || src.ends_with("__json.dumps(__F))\n"));
            assert!(same(&J::String(src.clone()), &c["source"]));
        }
    }
}
