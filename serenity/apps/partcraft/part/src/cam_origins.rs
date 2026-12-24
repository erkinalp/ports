//! cam-origins.js — the names of the work origins as the G-code header writes them (a leaf module: cam.js re-exports
//! it, and the post engine, which cam.js imports, needs it without importing cam.js back — the compute worker's loader
//! refuses import cycles).

// English on purpose: the posts write these into the G-code header comment; the UI shows `origin_label` in cam.js
/// The work origins, key → the English name the G-code header writes.
pub const ORIGINS: [(&str, &str); 6] = [
    ("stock-top-min", "Stock top, front left corner"),
    ("stock-top-centre", "Stock top, center"),
    ("stock-bottom-min", "Stock bottom, front left corner"),
    ("stock-bottom-centre", "Stock bottom, center"),
    ("model-top-centre", "Model top, center"),
    ("model-origin", "Model origin"),
];

/// Is this a work origin key?
pub fn origin_known(key: &str) -> bool {
    ORIGINS.iter().any(|(k, _)| *k == key)
}

/// The English name of a work origin key (as the G-code comment writes it).
pub fn origin_name(key: &str) -> Option<&'static str> {
    ORIGINS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}
