//! CadCraft L1: the settings of one print job, and named presets of them.
//!
//! The shape is ported from `craft-libs`' `craft-print` crate (`Job`, `Duplex`, `OutputColor`, its saved presets),
//! the print dialog the Craft apps share so a print never goes through the system one; only the job's contract is
//! kept. There is no spooler, no CUPS and no driver code here: the PDF path writes the job's page now, and the IPP
//! transport reads the same struct once a printer is chosen.
//!
//! The printer is a queue id (`host:port/ipp/print`, or a name from the person's printer list); `None` means the
//! machine's default, which only the transport can resolve. Copies are clamped when sent, not when typed, so a
//! dialog can hold a number someone is still typing. `duplex` and `colour` are `Option`: `None` keeps whatever the
//! printer is set to.

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use serde_json::{Map, Value, json};

/// The most copies one job may ask for (craft-print clamps `Job::copies` to this when it sends).
pub const MAX_COPIES: u32 = 999;

/// Two-sided printing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Duplex {
    /// One side of each sheet.
    #[default]
    Off,
    /// Both sides, flipping on the long edge (books, portrait pages).
    LongEdge,
    /// Both sides, flipping on the short edge (calendars, landscape pages).
    ShortEdge,
}

impl Duplex {
    /// The job's own spelling, as JSON and the dialog's preset text store it.
    pub fn key(self) -> &'static str {
        match self {
            Duplex::Off => "off",
            Duplex::LongEdge => "long-edge",
            Duplex::ShortEdge => "short-edge",
        }
    }

    /// The two-sided setting a saved value names; `None` for a value this version does not know.
    pub fn parse(s: &str) -> Option<Duplex> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "simplex" | "one-sided" => Some(Duplex::Off),
            "long-edge" | "long" | "book" => Some(Duplex::LongEdge),
            "short-edge" | "short" | "calendar" => Some(Duplex::ShortEdge),
            _ => None,
        }
    }
}

/// An explicit colour choice for one job; `None` keeps the printer's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Colour output.
    Colour,
    /// Grey output (the page is drawn grey, and the printer is asked for monochrome).
    Monochrome,
}

impl Colour {
    /// The job's own spelling.
    pub fn key(self) -> &'static str {
        match self {
            Colour::Colour => "colour",
            Colour::Monochrome => "monochrome",
        }
    }

    /// The colour setting a saved value names; `None` for a value this version does not know.
    pub fn parse(s: &str) -> Option<Colour> {
        match s.trim().to_ascii_lowercase().as_str() {
            "colour" | "color" | "colour-print" => Some(Colour::Colour),
            "monochrome" | "grayscale" | "greyscale" | "gray" | "grey" | "mono" => Some(Colour::Monochrome),
            _ => None,
        }
    }
}

/// The settings of one print job (craft-print's `Job`, without the Windows and PPD-only fields).
#[derive(Clone, Debug, PartialEq)]
pub struct PrintJob {
    /// The queue to print on; `None` is the machine's default printer.
    pub printer: Option<String>,
    /// Copies asked for; clamped to `1..=MAX_COPIES` when sent.
    pub copies: u32,
    /// Whether copies of a multi-page document come out as complete sets.
    pub collate: bool,
    /// `None` keeps the printer's duplex default.
    pub duplex: Option<Duplex>,
    /// `None` keeps the printer's colour default.
    pub colour: Option<Colour>,
    /// The job's name in the queue, and the drawing's title.
    pub title: String,
}

impl Default for PrintJob {
    fn default() -> PrintJob {
        PrintJob { printer: None, copies: 1, collate: true, duplex: None, colour: None, title: String::new() }
    }
}

impl PrintJob {
    /// The copy count a transport sends: what was typed, clamped to the printer's range.
    pub fn copies_sent(&self) -> u32 {
        self.copies.clamp(1, MAX_COPIES)
    }

    /// The job as JSON, which the drawing and the preset file store.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("printer".into(), self.printer.as_ref().map_or(Value::Null, |p| json!(p)));
        m.insert("copies".into(), json!(self.copies));
        m.insert("collate".into(), json!(self.collate));
        m.insert("duplex".into(), self.duplex.map_or(Value::Null, |d| json!(d.key())));
        m.insert("colour".into(), self.colour.map_or(Value::Null, |c| json!(c.key())));
        m.insert("title".into(), json!(self.title));
        Value::Object(m)
    }

    /// The job a saved object names, field by field; an absent or unreadable field takes its default.
    pub fn from_json(v: &Value) -> PrintJob {
        let d = PrintJob::default();
        PrintJob {
            printer: v.get("printer").and_then(Value::as_str).map(str::to_string).filter(|p| !p.trim().is_empty()),
            copies: v.get("copies").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(d.copies),
            collate: v.get("collate").and_then(Value::as_bool).unwrap_or(d.collate),
            duplex: v.get("duplex").and_then(Value::as_str).and_then(Duplex::parse),
            colour: v.get("colour").and_then(Value::as_str).and_then(Colour::parse),
            title: v.get("title").and_then(Value::as_str).unwrap_or(&d.title).to_string(),
        }
    }
}

/// One saved set of print settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// The name the dialog's preset row shows and the person typed.
    pub name: String,
    /// The settings the name stands for.
    pub job: PrintJob,
}

/// The named presets of one document, or of the person's settings, in the order they were saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presets {
    list: Vec<Preset>,
}

impl Presets {
    /// No presets.
    pub fn new() -> Presets {
        Presets::default()
    }

    /// How many presets there are.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The names, in the order saved.
    pub fn names(&self) -> Vec<&str> {
        self.list.iter().map(|p| p.name.as_str()).collect()
    }

    /// The settings a name stands for.
    pub fn get(&self, name: &str) -> Option<&PrintJob> {
        self.list.iter().find(|p| p.name == name.trim()).map(|p| &p.job)
    }

    /// Save settings under a name: replaces the same name, or adds it at the end. A blank name is refused.
    pub fn set(&mut self, name: &str, job: PrintJob) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.list.iter_mut().find(|p| p.name == name) {
            Some(p) => p.job = job,
            None => self.list.push(Preset { name: name.to_string(), job }),
        }
        true
    }

    /// Forget a name; whether there was one.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|p| p.name != name.trim());
        before != self.list.len()
    }

    /// The presets as JSON (`{"presets": [{"name": …, "job": {…}}, …]}`).
    pub fn to_json(&self) -> Value {
        let items: Vec<Value> = self.list.iter().map(|p| json!({"name": p.name, "job": p.job.to_json()})).collect();
        json!({"presets": items})
    }

    /// The presets a saved object names; a broken entry is skipped rather than losing the others.
    pub fn from_json(v: &Value) -> Presets {
        let mut out = Presets::new();
        if let Some(items) = v.get("presets").and_then(Value::as_array) {
            for item in items {
                let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                let job = item.get("job").map_or_else(PrintJob::default, PrintJob::from_json);
                out.set(name, job);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_clamped_when_sent() {
        let mut job = PrintJob::default();
        assert_eq!(job.copies_sent(), 1);
        job.copies = 0;
        assert_eq!(job.copies_sent(), 1);
        job.copies = MAX_COPIES;
        assert_eq!(job.copies_sent(), MAX_COPIES);
        job.copies = 1_000;
        assert_eq!(job.copies_sent(), MAX_COPIES);
    }

    #[test]
    fn a_job_round_trips_through_json() {
        let job = PrintJob {
            printer: Some("192.168.1.5:631/ipp/print".into()),
            copies: 3,
            collate: false,
            duplex: Some(Duplex::ShortEdge),
            colour: Some(Colour::Monochrome),
            title: "Site plan".into(),
        };
        assert_eq!(PrintJob::from_json(&job.to_json()), job);
    }

    #[test]
    fn missing_fields_take_defaults() {
        assert_eq!(PrintJob::from_json(&json!({})), PrintJob::default());
        let relaxed = PrintJob::from_json(&json!({"copies": "three", "duplex": "diagonal", "colour": "sepia"}));
        assert_eq!(relaxed, PrintJob::default());
    }

    #[test]
    fn duplex_and_colour_parse_their_spellings() {
        assert_eq!(Duplex::parse("long-edge"), Some(Duplex::LongEdge));
        assert_eq!(Duplex::parse(" Long "), Some(Duplex::LongEdge));
        assert_eq!(Duplex::parse("simplex"), Some(Duplex::Off));
        assert_eq!(Duplex::parse("diagonal"), None);
        assert_eq!(Colour::parse("gray"), Some(Colour::Monochrome));
        assert_eq!(Colour::parse("Color"), Some(Colour::Colour));
        assert_eq!(Colour::parse("sepia"), None);
    }

    #[test]
    fn presets_replace_by_name_and_keep_order() {
        let mut ps = Presets::new();
        assert!(ps.set("Shop", PrintJob { copies: 2, ..PrintJob::default() }));
        assert!(ps.set("Council", PrintJob::default()));
        assert!(ps.set("Shop", PrintJob { copies: 5, ..PrintJob::default() }));
        assert_eq!(ps.names(), vec!["Shop", "Council"]);
        assert_eq!(ps.get("Shop").map(PrintJob::copies_sent), Some(5));
        assert!(!ps.set("  ", PrintJob::default()));
        assert!(ps.remove("Council"));
        assert!(!ps.remove("Council"));
        assert_eq!(ps.len(), 1);
    }

    #[test]
    fn presets_round_trip_through_json() {
        let mut ps = Presets::new();
        ps.set("A3 duplex", PrintJob { duplex: Some(Duplex::LongEdge), title: "Plan".into(), ..PrintJob::default() });
        ps.set("Monochrome 2 up", PrintJob { colour: Some(Colour::Monochrome), copies: 6, ..PrintJob::default() });
        assert_eq!(Presets::from_json(&ps.to_json()), ps);
    }
}
