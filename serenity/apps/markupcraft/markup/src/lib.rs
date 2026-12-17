//! CadCraft L2: MarkupCraft's engine — the Rust form of the DOM-free modules of MarkupCraft 0.5
//! (`assets/apps/markupcraft/dev/`): `model.js` (the [`model::Store`] with undo / redo, makeMarkup, threads),
//! `shapes.js` (one display list for screen and PDF), `geom.js` (grips, moving, picking, alignment), `font.js`
//! (Helvetica metrics, wrapping, WinAnsi), `units.js` (lengths, scales, areas), `arcs.js`, `holes.js`,
//! `columns.js`, `imagestamp.js`, `titleblock.js` (sheet number and title from page text), `chest.js` (tool chest),
//! `clip.js` (clipboard), `csv.js`, `bcf.js` (BCF 2.1 zip), `bcf-read.js` (BCF import), `compare.js` (sheet-compare
//! mixing), `xlsx.js` + `summary.js` (the workbook summary), `slip.js` (slip-sheeting), `link.js` (sheet links and
//! callouts), `spaces.js` / `sketch.js` / `legend.js` ([`spaces`]), `textsearch.js` (find text), `vecdiff.js` (compare
//! by vector paths) and the DOM-free halves of `pages.js`, `blank.js` and `bookmarks.js` ([`pages`]), with the words of
//! `i18n.js` over the 0.5 English catalog and addons.js `cleanAddonData`.
//!
//! Units: PDF user space (points, y up). Every function is ported one for one with the same order of floating-point
//! operations and V8's `Math` / number formatting (through `cc-cad::js` and `cc-m3d::js` / `jsmath`), and is checked
//! against the frozen JS by `forks/tools/mkdiff.mjs` (`cadcraft-cli markup`) at zero tolerance.
//!
//! Time and ids never come from the system inside the engine: a [`model::Env`] (the clock, the id counter) is
//! passed in, so a session replays exactly. Untrusted input (clips, tool chests, private data in files) is checked
//! field by field with the JS's caps (2 000 clip items, 500 tools, 100 000 points, ±10^7 coordinates, 200 holes).

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable,
    clippy::indexing_slicing
)]
#![deny(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]
// `!(x > y)` is how the JS says "not greater, or NaN": kept as written for parity.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
// counts are JS numbers (f64) by design
#![allow(clippy::cast_precision_loss)]

pub mod addon_job;
pub mod addons;
pub mod arc_tool;
pub mod arcs;
pub mod arcs_lib;
pub mod areaclip;
pub mod autosave;
pub mod batchlink;
pub mod bcf;
pub mod bcfread;
pub mod bidi;
pub mod bookmarks;
pub mod bundle_plan;
pub mod bundle_read;
pub mod bundle_standards;
pub mod bundle_zip;
pub mod calc_report;
pub mod changes;
pub mod chest;
pub mod chunks;
pub mod content_clip;
pub mod clip;
pub mod collate;
pub mod columns;
pub mod compare;
pub mod credits;
pub mod csv;
pub mod doc_pdf;
pub mod en;
pub mod font;
pub mod font_faces;
pub mod forms;
pub mod freetext;
pub mod geom;
pub mod geom2d;
pub mod geomvec;
pub mod hazop;
pub mod history;
pub mod holes;
pub mod i18n;
pub mod ids;
pub mod imagestamp;
pub mod input_mouse;
pub mod issuelog;
pub mod issuelog_host;
pub mod journal;
pub mod js;
pub mod json;
pub mod lasso_core;
pub mod lencalc;
pub mod link;
pub mod live_classroom;
pub mod live_crypto;
pub mod live_follow;
pub mod live_presence;
pub mod markupsettings;
pub mod md_blocks;
pub mod model;
pub mod myobj_client;
pub mod myobj_folders;
pub mod nfd;
pub mod notes;
pub mod ocr;
pub mod pages;
pub mod pagesize;
pub mod pdf_font;
pub mod pen_clean;
pub mod permit;
pub mod picture;
pub mod private_notes;
pub mod problems;
pub mod progress;
pub mod records;
pub mod redline;
pub mod report_outline;
pub mod review_link;
pub mod script;
pub mod script2;
pub mod shell_mount;
pub mod shapes;
pub mod sidecar;
pub mod signoff;
pub mod sketch;
pub mod slip;
pub mod spaces;
pub mod summary;
pub mod tables;
pub mod tables_formula;
pub mod tables_signoff;
pub mod tasks;
pub mod textsearch;
pub mod textselect;
pub mod titleblock;
pub mod toolkeys;
pub mod uiutil;
pub mod undo_report;
pub mod unitprefs;
pub mod units;
pub mod unittable;
pub mod util;
pub mod vecdiff;
pub mod viewports;
pub mod voice;
pub mod wheel_pad;
pub mod worksheet;
pub mod workspace;
pub mod xlsx;

pub use model::{Env, Markup, Store};
