//! `pack(value).length` of `live-client.js`: the msgpack length of a JSON value as `sizeOfOps` measures an edit
//! (`pack(ops).length`). Safe integers take the integer forms (fixint / uint8/16/32/64, negative fixint /
//! int8/16/32/64) and every other number a float64; strings use their UTF-8 length; arrays and maps the fix/16/32
//! heads; null and booleans are one byte. A value nested deeper than 512 levels makes the JS `pack` throw and
//! `sizeOfOps` answer 0 — here the length is 0.

use serde_json::Value;

/// Bytes `pack(value)` writes, or 0 when the value is too deep for the JS packer.
pub fn packed_len(v: &Value) -> f64 {
    len(v, 0).unwrap_or(0.0)
}

fn len(v: &Value, depth: usize) -> Option<f64> {
    if depth > 512 {
        return None;
    }
    Some(match v {
        Value::Null | Value::Bool(_) => 1.0,
        Value::Number(n) => {
            let f = n.as_f64()?;
            if f.is_finite() && f.fract() == 0.0 && f.abs() <= 9007199254740991.0 { int_len(f) } else { 9.0 }
        }
        Value::String(s) => str_len(s),
        Value::Array(a) => {
            let mut total = head_len(a.len());
            for x in a {
                total += len(x, depth + 1)?;
            }
            total
        }
        Value::Object(m) => {
            let mut total = head_len(m.len());
            for (k, x) in m {
                total += str_len(k) + len(x, depth + 1)?;
            }
            total
        }
    })
}

fn int_len(v: f64) -> f64 {
    if v >= 0.0 {
        if v < 128.0 {
            1.0
        } else if v < 256.0 {
            2.0
        } else if v < 65536.0 {
            3.0
        } else if v < 4294967296.0 {
            5.0
        } else {
            9.0
        }
    } else if v >= -32.0 {
        1.0
    } else if v >= -128.0 {
        2.0
    } else if v >= -32768.0 {
        3.0
    } else if v >= -2147483648.0 {
        5.0
    } else {
        9.0
    }
}

fn str_len(s: &str) -> f64 {
    let n = s.len() as f64;
    if n < 32.0 {
        1.0 + n
    } else if n < 256.0 {
        2.0 + n
    } else if n < 65536.0 {
        3.0 + n
    } else {
        5.0 + n
    }
}

fn head_len(n: usize) -> f64 {
    let n = n as f64;
    if n < 16.0 {
        1.0
    } else if n < 65536.0 {
        3.0
    } else {
        5.0
    }
}
