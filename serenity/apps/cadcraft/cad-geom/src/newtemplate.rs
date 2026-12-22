//! new-template.js (CadCraft 0.16.0, MW.1111): a drawing of your own as the template every new drawing starts from.
//! The rules and the store, with the stores passed in (the drawing's bytes in a blob store, only the name, date and
//! counts in a small keyed store), so a test fakes them. Ported function for function.
//!
//! ```text
//! TemplateKeeper::new(blobs, small)
//!   .template_info()            the info line, or None
//!   .save_template(bytes, opts) Ok(()) or Err(Empty | Size | Exists | Store)
//!   .read_template()            the kept drawing; None when none is kept
//!   .clear_template()
//! template_wins(kept)           true when Default Policies must not be applied
//! ```
//!
//! Differences from the reference, each for a stated reason:
//! - the stores are synchronous (the reference's IndexedDB store is async because a browser's is; a file or a database
//!   here is not);
//! - the time is given (`now`, an ISO 8601 string), not read from a clock, so the model is pure;
//! - a name is cut at 120 characters, the reference's at 120 UTF-16 units (the same except for characters outside the
//!   basic plane);
//! - the info line's size and counts are cleaned (a stored line that holds junk gives zeros), the reference passes the
//!   parsed object on as it is.
//!
//! Not ported: the dialog (`new-template-ui.js`), `idbStore` and `localSmall` (the browser's stores) and NEW's copy of
//! the template (`open-ui.js` `templateCopy`): this port has no NEW path that opens a drawing from bytes in the engine.

use serde_json::{Value, json};

/// A template may be at most this many bytes.
pub const MAX_TEMPLATE_BYTES: usize = 20 * 1024 * 1024;
const KEY: &str = "cadcraft.newtemplate";
const BYTES_KEY: &str = "template";

/// The small store (sync, tiny): the info line.
pub trait SmallStore {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: &str);
    fn del(&mut self, key: &str);
}

/// The kept drawing: its bytes (our own DWG, or a DWG / DXF a person picked, kept as picked), its name and format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    pub bytes: Vec<u8>,
    pub name: String,
    pub format: String,
}

/// The blob store; an error is the store's reason, in words.
pub trait BlobStore {
    fn get(&self, key: &str) -> Result<Option<Blob>, String>;
    fn set(&mut self, key: &str, value: Blob) -> Result<(), String>;
    fn del(&mut self, key: &str) -> Result<(), String>;
}

/// `templateInfo()`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateInfo {
    pub name: String,
    pub size: u64,
    pub saved_at: String,
    pub objects: i64,
    pub layers: i64,
    pub format: String,
}

/// What `saveTemplate` takes besides the bytes (the reference's defaults: name "template", format "dwg", counts 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveOpts {
    pub name: String,
    pub format: String,
    pub objects: i32,
    pub layers: i32,
    pub replace: bool,
    /// the time now, ISO 8601 (the reference's `new Date().toISOString()`)
    pub now: String,
}

impl Default for SaveOpts {
    fn default() -> Self {
        SaveOpts { name: "template".into(), format: "dwg".into(), objects: 0, layers: 0, replace: false, now: String::new() }
    }
}

/// Why `saveTemplate` refused (`why`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveErr {
    /// no bytes
    Empty,
    /// more than [`MAX_TEMPLATE_BYTES`]
    Size { max: usize, size: usize },
    /// one is kept already: the caller asks, then passes `replace`
    Exists(TemplateInfo),
    /// the store would not keep it; the store's reason
    Store(String),
}

/// Why `readTemplate` failed (it throws in the reference).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadErr {
    pub message: String,
    /// the info line says there is a template, the store holds none
    pub missing: bool,
}

pub struct TemplateKeeper<B: BlobStore, S: SmallStore> {
    pub blobs: B,
    pub small: S,
}

fn cut(s: &str) -> String {
    s.chars().take(120).collect()
}

impl<B: BlobStore, S: SmallStore> TemplateKeeper<B, S> {
    pub fn new(blobs: B, small: S) -> Self {
        TemplateKeeper { blobs, small }
    }

    /// `templateInfo()`: the info line; None when it is missing or is not an object with a text `name`.
    pub fn template_info(&self) -> Option<TemplateInfo> {
        let v: Value = serde_json::from_str(&self.small.get(KEY)?).ok()?;
        let name = v.get("name")?.as_str()?.to_string();
        let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        Some(TemplateInfo {
            name,
            size: n("size").map_or(0, |x| x.max(0.0) as u64),
            saved_at: text("savedAt"),
            objects: n("objects").map_or(0, |x| x as i64),
            layers: n("layers").map_or(0, |x| x as i64),
            format: text("format"),
        })
    }

    /// `saveTemplate(bytes, opts)`
    pub fn save_template(&mut self, bytes: &[u8], o: &SaveOpts) -> Result<(), SaveErr> {
        if bytes.is_empty() {
            return Err(SaveErr::Empty);
        }
        if bytes.len() > MAX_TEMPLATE_BYTES {
            return Err(SaveErr::Size { max: MAX_TEMPLATE_BYTES, size: bytes.len() });
        }
        if let Some(cur) = self.template_info().filter(|_| !o.replace) {
            return Err(SaveErr::Exists(cur));
        }
        let blob = Blob { bytes: bytes.to_vec(), name: cut(&o.name), format: o.format.clone() };
        self.blobs.set(BYTES_KEY, blob).map_err(SaveErr::Store)?;
        let line = json!({ "name": cut(&o.name), "size": bytes.len(), "savedAt": o.now, "objects": o.objects, "layers": o.layers, "format": o.format });
        self.small.set(KEY, &line.to_string());
        Ok(())
    }

    /// `readTemplate()`: the kept drawing, or None when there is none (read at every NEW, never cached).
    pub fn read_template(&self) -> Result<Option<Blob>, ReadErr> {
        if self.template_info().is_none() {
            return Ok(None);
        }
        match self.blobs.get(BYTES_KEY) {
            Ok(Some(b)) if !b.bytes.is_empty() => Ok(Some(b)),
            Ok(_) => Err(ReadErr { message: "The template is missing from this browser.".into(), missing: true }),
            Err(why) => Err(ReadErr { message: why, missing: false }),
        }
    }

    /// `clearTemplate()`: the info line goes; a store that fails changes nothing (the template is off).
    pub fn clear_template(&mut self) {
        self.small.del(KEY);
        let _ = self.blobs.del(BYTES_KEY);
    }
}

/// What the host is asked to do (`host.newTemplate(mode)`): the dialog, or one of the words of -NEWTEMPLATE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateMode {
    Dialog,
    Use,
    File,
    None,
    Show,
}

/// `templateWins(templateKept)`: with a template its own units, length format and text height stand.
pub fn template_wins(template_kept: bool) -> bool {
    template_kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Small(HashMap<String, String>);
    impl SmallStore for Small {
        fn get(&self, k: &str) -> Option<String> {
            self.0.get(k).cloned()
        }
        fn set(&mut self, k: &str, v: &str) {
            self.0.insert(k.into(), v.into());
        }
        fn del(&mut self, k: &str) {
            self.0.remove(k);
        }
    }

    #[derive(Default)]
    struct Blobs {
        m: HashMap<String, Blob>,
        fail: Option<String>,
    }
    impl BlobStore for Blobs {
        fn get(&self, k: &str) -> Result<Option<Blob>, String> {
            self.fail.clone().map_or(Ok(self.m.get(k).cloned()), Err)
        }
        fn set(&mut self, k: &str, v: Blob) -> Result<(), String> {
            if let Some(why) = self.fail.clone() {
                return Err(why);
            }
            self.m.insert(k.into(), v);
            Ok(())
        }
        fn del(&mut self, k: &str) -> Result<(), String> {
            if let Some(why) = self.fail.clone() {
                return Err(why);
            }
            self.m.remove(k);
            Ok(())
        }
    }

    fn keeper() -> TemplateKeeper<Blobs, Small> {
        TemplateKeeper::new(Blobs::default(), Small::default())
    }
    fn opts(name: &str) -> SaveOpts {
        SaveOpts { name: name.into(), objects: 12, layers: 3, now: "2026-12-22T10:00:00.000Z".into(), ..SaveOpts::default() }
    }

    // Expected values: read from new-template.js (the rules are its branches; it has no test of its own in the reference).
    #[test]
    fn a_template_is_kept_read_and_cleared() {
        let mut k = keeper();
        assert_eq!(k.template_info(), None);
        assert_eq!(k.read_template(), Ok(None));
        assert_eq!(k.save_template(&[1, 2, 3], &opts("Mine")), Ok(()));
        let i = k.template_info().expect("kept");
        assert_eq!((i.name.as_str(), i.size, i.objects, i.layers, i.format.as_str()), ("Mine", 3, 12, 3, "dwg"));
        assert_eq!(i.saved_at, "2026-12-22T10:00:00.000Z");
        assert_eq!(k.read_template().map(|b| b.map(|b| b.bytes)), Ok(Some(vec![1, 2, 3])));
        k.clear_template();
        assert_eq!(k.template_info(), None);
        assert_eq!(k.read_template(), Ok(None));
    }

    #[test]
    fn the_refusals() {
        let mut k = keeper();
        assert_eq!(k.save_template(&[], &opts("x")), Err(SaveErr::Empty));
        let big = vec![0u8; MAX_TEMPLATE_BYTES + 1];
        assert_eq!(k.save_template(&big, &opts("x")), Err(SaveErr::Size { max: MAX_TEMPLATE_BYTES, size: MAX_TEMPLATE_BYTES + 1 }));
        assert_eq!(k.save_template(&big[..MAX_TEMPLATE_BYTES], &opts("x")), Ok(()), "exactly the most is allowed");
        let Err(SaveErr::Exists(cur)) = k.save_template(&[1], &opts("y")) else { panic!("a kept template is not replaced unasked") };
        assert_eq!(cur.name, "x");
        assert_eq!(k.save_template(&[1], &SaveOpts { replace: true, ..opts("y") }), Ok(()));
        assert_eq!(k.template_info().map(|i| i.name), Some("y".into()));
        let mut k = keeper();
        k.blobs.fail = Some("quota".into());
        assert_eq!(k.save_template(&[1], &opts("x")), Err(SaveErr::Store("quota".into())));
        assert_eq!(k.template_info(), None, "nothing is half kept");
    }

    #[test]
    fn a_template_gone_from_the_store_is_said_not_hidden() {
        let mut k = keeper();
        k.small.set(KEY, r#"{"name":"Gone"}"#);
        assert_eq!(k.read_template().map_err(|e| e.missing), Err(true));
        k.blobs.fail = Some("blocked".into());
        assert_eq!(k.read_template().map_err(|e| (e.missing, e.message)), Err((false, "blocked".into())));
        k.clear_template();
        assert_eq!(k.template_info(), None, "the info line goes even when the store fails");
    }

    #[test]
    fn hostile_info_lines_and_names() {
        let mut k = keeper();
        for junk in ["", "null", "[1]", "7", r#"{"name":7}"#, "{not json", r#"{"nom":"x"}"#] {
            k.small.set(KEY, junk);
            assert_eq!(k.template_info(), None, "{junk}");
        }
        k.small.set(KEY, r#"{"name":"A","size":-5,"objects":"many","layers":null}"#);
        let i = k.template_info().expect("a name is enough");
        assert_eq!((i.size, i.objects, i.layers), (0, 0, 0));
        let long = "é".repeat(500);
        k.small.del(KEY);
        assert_eq!(k.save_template(&[9], &opts(&long)), Ok(()));
        assert_eq!(k.template_info().map(|i| i.name.chars().count()), Some(120));
        assert!(template_wins(true) && !template_wins(false));
    }
}
