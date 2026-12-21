//! cloud-types.js (0.6 PF.2 / PF.3): which files are point clouds — the extensions the readers open, the scanners' own
//! formats (never read; a card says how to export E57 or LAS), the signature sniffing (LASF, ASTM-E57, ADOCT) and the
//! accept list.

use serde_json::{Value, json};

/// `CLOUD_READ`: the extensions the readers open (pointcloud.js).
pub const CLOUD_READ: [&str; 8] = ["las", "laz", "xyz", "pts", "ply", "pcd", "ptx", "e57"];

/// `CLOUD_NATIVE`: the scanner makers' own formats — id → `{ name }` (never read).
pub fn cloud_native() -> Value {
    json!({
        "rcp": { "name": "ReCap project" },
        "rcs": { "name": "ReCap scan" },
        "fls": { "name": "FARO scan" },
        "lgs": { "name": "Leica LGS" },
        "tzf": { "name": "Trimble scan" },
        "zfs": { "name": "Z+F scan" }
    })
}

/// `CLOUD_ACCEPT`: the `<input type=file accept>` list, e.g. `.las,.laz,…`.
pub fn cloud_accept() -> String {
    CLOUD_READ.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(",")
}

fn ext_of(name: &str) -> String {
    let s = if name.is_empty() { "" } else { name };
    match s.rfind('.') {
        None => String::new(),
        Some(i) => s[i + 1..].to_lowercase(),
    }
}

fn starts(h: Option<&[u8]>, s: &str) -> bool {
    let Some(h) = h else { return false };
    let sb = s.as_bytes();
    h.len() >= sb.len() && h.iter().zip(sb.iter()).all(|(a, b)| a == b)
}

/// `cloudSignature(head)`: `las` (LASF), `e57` (ASTM-E57), `rcs` (ADOCT), else None.
pub fn cloud_signature(head: Option<&[u8]>) -> Option<&'static str> {
    if starts(head, "LASF") {
        return Some("las");
    }
    if starts(head, "ASTM-E57") {
        return Some("e57");
    }
    if starts(head, "ADOCT") {
        return Some("rcs");
    }
    None
}

/// `nativeCloud(name, head)`: the scanner format's id by extension, else `rcs` by its ADOCT signature, else None.
pub fn native_cloud(name: &str, head: Option<&[u8]>) -> Option<String> {
    let e = ext_of(name);
    if !e.is_empty() && cloud_native().get(&e).is_some() {
        return Some(e);
    }
    (cloud_signature(head) == Some("rcs")).then(|| "rcs".to_string())
}

/// `isCloudFile(name, head)`: a readable extension, a scanner format's extension, or any cloud signature.
pub fn is_cloud_file(name: &str, head: Option<&[u8]>) -> bool {
    let e = ext_of(name);
    CLOUD_READ.contains(&e.as_str()) || (!e.is_empty() && cloud_native().get(&e).is_some()) || cloud_signature(head).is_some()
}
