//! `bundle/read.js` (the pure helpers) — Archicad project signatures and project bundles (MarkupCraft 0.6 DF.12, shared
//! since 0.8 BIM-BUNDLE-OPEN). DOM-free; no app imports.
//!
//! (a) `archicad_signature(head)`: the eight bytes "ROF FDB " (52 4F 46 20 46 44 42 20); `archicad_verdict(name, head)` →
//!     "project" (signature found), "renamed" (an Archicad extension without the signature), or None.
//! (b) a project bundle is a zip with `manifest.json` (BUNDLE_FORMAT 'cadcraft-project-bundle', BUNDLE_VERSION 1);
//!     `safe_entry_name` is a safe zip entry name: relative, '/'-separated, no '..', no drive letters.
//! Open: the `ZipIndex` zip reader, `read_manifest` (the manifest cleaner), `open_bundle`.

use crate::js::len16;

pub const ARCHICAD_SIG: [u8; 8] = [0x52, 0x4f, 0x46, 0x20, 0x46, 0x44, 0x42, 0x20];
pub const ARCHICAD_EXTS: [&str; 4] = ["pln", "pla", "tpl", "bpn"];
pub const BUNDLE_FORMAT: &str = "cadcraft-project-bundle";
pub const BUNDLE_VERSION: i64 = 1;

/// True when the first bytes of a file are the Archicad project signature.
pub fn archicad_signature(head: Option<&[u8]>) -> bool {
    match head {
        Some(h) if h.len() >= ARCHICAD_SIG.len() => h[..ARCHICAD_SIG.len()] == ARCHICAD_SIG,
        _ => false,
    }
}

/// What to say about a file named like an Archicad project (or carrying its signature).
/// → Some("project") (signature found), Some("renamed") (an Archicad extension without the signature), or None.
pub fn archicad_verdict(name: &str, head: Option<&[u8]>) -> Option<&'static str> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if archicad_signature(head) {
        return Some("project");
    }
    if ARCHICAD_EXTS.contains(&ext.as_str()) {
        return Some("renamed");
    }
    None
}

/// A safe zip entry name: relative, '/'-separated, no '..', no drive letters.
pub fn safe_entry_name(n: &str) -> bool {
    if n.is_empty() || len16(n) > 255 {
        return false;
    }
    let b = n.as_bytes();
    if n.starts_with('/') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || n.contains('\\') || n.contains('\0') {
        return false;
    }
    !n.split('/').any(|p| p == ".." || p == ".")
}

/// A zip is a bundle when it holds `manifest.json` at its root.
pub fn is_bundle(has: &dyn Fn(&str) -> bool) -> bool {
    has("manifest.json")
}
