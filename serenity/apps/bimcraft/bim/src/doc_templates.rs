//! doc-templates.js + the pure half of doc-fields.js — the example trade templates for Documents from the model
//! (0.8 SU.889, session sx-tags; the JavaScript 0.14.0 `app/doc-templates.js` and `app/doc-fields.js`).
//!
//! Each template is `{ id, name (a lang key), trade (a lang key), tags (definitions it reads: "Add this template's
//! tags" adds the missing ones), text }`. The seven shipped templates are the doors, walls, working-drawing schedules,
//! specification, client pack, stage report and calculation example (0.10 BK.47, BK.142). Their texts are document
//! content (English examples a person edits).
//!
//! The fields registry (`doc-fields.js`, no DOM in the registry; `decoratePreview` is its one DOM part and stays in
//! the UI): a module that owns something a document should print registers a field here and `doc-ui.js` hands them on.
//!   register_doc_field(name, fn)   fn(argument text) → Markdown, or None = not available (names lower-cased)
//!   doc_fields() → the registered names in registration order
//!   note_figures(head, lines) / reset_figures() / figure_tables()   which elements stand behind each table line
//!   md_escape(v) / md_table(head, rows)   Markdown escaping and a table (cells escaped here)

#![allow(clippy::arithmetic_side_effects)]

use serde_json::Value as J;

/// One tag definition a template reads (and the project may be missing).
#[derive(Debug, Clone, PartialEq)]
pub struct TagDef {
    pub name: &'static str,
    pub kind: &'static str,
    pub values: Vec<J>,
    pub classes: Vec<&'static str>,
    pub note: &'static str,
}

impl TagDef {
    /// The JS shape of a definition.
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "name": self.name,
            "kind": self.kind,
            "values": self.values,
            "classes": self.classes,
            "note": self.note,
        })
    }
}

/// `TEMPLATE_TAGS`: the five tag definitions the templates use, by key (`fire`, `doorFinish`, `hardware`,
/// `wallFinish`, `lining`).
pub fn template_tags() -> Vec<(&'static str, TagDef)> {
    vec![
        (
            "fire",
            TagDef {
                name: "Fire rating",
                kind: "integer",
                values: vec![J::from(0), J::from(20), J::from(30), J::from(45), J::from(60), J::from(90), J::from(120)],
                classes: vec![],
                note: "Minutes",
            },
        ),
        (
            "doorFinish",
            TagDef {
                name: "Door finish",
                kind: "text",
                values: vec![
                    J::String("Paint grade".into()),
                    J::String("Oak veneer".into()),
                    J::String("Laminate".into()),
                    J::String("Factory primed".into()),
                ],
                classes: vec!["IfcDoor"],
                note: "",
            },
        ),
        ("hardware", TagDef { name: "Hardware set", kind: "text", values: vec![], classes: vec!["IfcDoor"], note: "" }),
        (
            "wallFinish",
            TagDef {
                name: "Wall finish",
                kind: "text",
                values: vec![
                    J::String("Paint".into()),
                    J::String("Tile".into()),
                    J::String("Wallpaper".into()),
                    J::String("Exposed".into()),
                ],
                classes: vec!["IfcWall"],
                note: "",
            },
        ),
        (
            "lining",
            TagDef {
                name: "Lining",
                kind: "text",
                values: vec![
                    J::String("12.5 mm board".into()),
                    J::String("2 x 12.5 mm board".into()),
                    J::String("15 mm fire board".into()),
                    J::String("None".into()),
                ],
                classes: vec!["IfcWall"],
                note: "",
            },
        ),
    ]
}

/// The definition of one `TEMPLATE_TAGS` key, or `None` for an unknown key.
pub fn tag_def(key: &str) -> Option<TagDef> {
    template_tags().into_iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

/// One trade template: id, lang keys for its name and trade, the definitions it reads, and its Markdown text.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub trade: &'static str,
    pub tags: Vec<TagDef>,
    pub text: &'static str,
}

const DOORS: &str = r####"# Doors and hardware

**Project:** {{project}}. **Model:** {{file}}. **Issued:** {{date}}.

Quantities are read from the model's quantity sets; finishes, fire ratings and hardware come from the model's tags.

## Summary

The project has {{count IfcDoor}} doors.

{{qty IfcDoor Area by Type}}

## Door schedule

{{table IfcDoor cols Mark, Type, Storey, Width, Height, tag:Door finish, tag:Fire rating, tag:Hardware set}}

## Doors by type

{{#group IfcDoor by Type}}
### {{value}}

{{count}} doors. Finishes: {{tag Door finish}}. Fire ratings: {{tag Fire rating}}.

{{#each}}
- **{{mark}} {{name}}** ({{storey}}): finish {{tag Door finish}}, hardware set {{tag Hardware set}}.
{{/each}}
{{/group}}

## Fire-rated doors

{{#each IfcDoor where Fire rating > 0}}
1. {{mark}} {{name}} on {{storey}}: {{tag Fire rating}} minutes, {{tag Door finish}}.
{{else}}
No door is tagged with a fire rating above 0.
{{/each}}

## Workmanship

Supply and install the doors above complete with frames, hardware to the named sets and the finishes stated. Check every opening
on site before ordering.
"####;

const WALLS: &str = r####"# Walls, linings and finishes

**Project:** {{project}}. **Model:** {{file}}. **Issued:** {{date}}.

## Quantities by wall type

{{qty IfcWall NetSideArea by Type}}

{{qty IfcWall Length by Type}}

## Quantities by finish

{{qty IfcWall NetSideArea by tag:Wall finish}}

## Wall types

{{#group IfcWall by Type}}
### {{value}}

{{count}} walls, {{sum NetSideArea}} net side area, {{sum Length}} long in all.

- Lining: {{tag Lining}}
- Finish: {{tag Wall finish}}
- Fire rating: {{tag Fire rating}}
{{/group}}

## Walls with no finish tagged

{{#each IfcWall where Wall finish hasnot}}
- {{name}} ({{type}}, {{storey}})
{{else}}
Every wall has a finish.
{{/each}}

## Workmanship

Areas are net of openings as the model's quantity sets state them. Allow for waste and laps when ordering.
"####;

const WORKING: &str = r####"# Working drawing schedules: {{project}}

File {{file}}, {{date}}.

## Doors

{{schedule doors}}

## Windows

{{schedule windows}}

## Finishes by room

{{schedule roomfinishes}}

## Finish quantities

{{schedule finishtotals}}
"####;

const SPECIFICATION: &str = r####"# Specification: {{project}}

File {{file}}, {{date}}.

{{specification}}
"####;

const CLIENT_PACK: &str = r####"# Client pack: {{project}}

Stage: {{stage}}. File {{file}}, {{date}}.

## The options compared

{{options}}

## Floor areas

{{areas}}

## Rooms

{{schedule rooms}}

## Drawings

{{sheets}}
"####;

const STAGE_REPORT: &str = r####"# Stage report: {{project}}

Stage: {{stage}}. File {{file}}, {{date}}.

## Floor areas

{{areas}}

## Options

{{options}}

## Drawings and their revisions

{{sheets}}

## Issue history

{{issues}}

## Changed since the last issue

{{changes}}

## Doors

{{schedule doors}}

## Windows

{{schedule windows}}
"####;

const CALC_EXAMPLE: &str = r####"# Calculation example

**Project:** {{project}}. **Model:** {{file}}. **Issued:** {{date}}.

A calculation block works out figures from the model. Each line is a name, an equals sign and a formula; a formula can use the names above it, numbers with units, and terms in square brackets that read the model: [count IfcDoor], [sum IfcWall NetSideArea]. The results print with their units, here and in the PDF and Word files. A line starting with # is a note.

## Paint for the walls

{{#calc Paint estimate}}
# read from the model
wall_area = [sum IfcWall NetSideArea]
# your assumptions: change them here
coats = 2
coverage = 10 m^2/L
waste = 1.1
# results
liters = wall_area * coats * waste / coverage to L
tins = ceil(liters / 5 L)
{{/calc}}

The walls have {{sum IfcWall NetSideArea}} of net side area, so the estimate is {{calc [sum IfcWall NetSideArea] * 2 * 1.1 / 10 round 1 unit L}} before rounding up to whole tins.

## Door hardware

{{#calc Hinges and handles}}
doors = [count IfcDoor]
hinges_per_door = 3
hinges = doors * hinges_per_door
handles = doors * 2
{{/calc}}

## Each door

{{#each IfcDoor}}
### {{name}}

{{#calc}}
width = [qty Width]
clear_opening = width - 100 mm
{{/calc}}
{{/each}}
"####;

/// `TEMPLATES`: the seven shipped example templates, in order.
pub fn templates() -> Vec<Template> {
    let mk = |id: &'static str, name: &'static str, trade: &'static str, tags: Vec<&str>, text: &'static str| Template {
        id,
        name,
        trade,
        tags: tags.into_iter().filter_map(tag_def).collect(),
        text,
    };
    vec![
        mk("doors", "sx.su889.tpl.doors", "sx.su889.trade.joinery", vec!["doorFinish", "fire", "hardware"], DOORS),
        mk("walls", "sx.su889.tpl.walls", "sx.su889.trade.finishes", vec!["wallFinish", "lining", "fire"], WALLS),
        mk("working", "sx.su889.tpl.working", "sx.su889.trade.working", vec![], WORKING),
        mk("spec", "sx.su889.tpl.spec", "sx.su889.trade.working", vec![], SPECIFICATION),
        mk("clientpack", "sx.su889.tpl.clientpack", "sx.su889.trade.presentation", vec![], CLIENT_PACK),
        mk("stagereport", "sx.su889.tpl.stagereport", "sx.su889.trade.presentation", vec![], STAGE_REPORT),
        mk("calcexample", "sx.su889.tpl.calcexample", "sx.su889.trade.working", vec![], CALC_EXAMPLE),
    ]
}

/// `missingTags(tpl, defs)`: the definitions a template reads that the project does not have yet (by name,
/// case-blind).
pub fn missing_tags(tpl: &Template, defs: &[TagDef]) -> Vec<TagDef> {
    let have: Vec<String> = defs.iter().map(|d| d.name.to_lowercase()).collect();
    tpl.tags.iter().filter(|d| !have.contains(&d.name.to_lowercase())).cloned().collect()
}

// ----------------------------------------------------------------------------------------------- the fields registry
/// Which elements stand behind one table line: the cells' text, the line's ids, and optional per-cell ids.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FigureLine {
    pub cells: Vec<String>,
    pub ids: Vec<String>,
    pub cell_ids: Vec<Option<Vec<String>>>,
}

/// A table a document field printed, matched in the preview by its headings and row count.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FigureTable {
    pub head: Vec<String>,
    pub lines: Vec<FigureLine>,
}

type FieldFn = Box<dyn Fn(&str) -> Option<String>>;

/// The document fields registry and its figure tables (the module-level `fields` Map and `figures` array of the JS).
pub struct DocFields {
    fields: Vec<(String, FieldFn)>,
    figures: Vec<FigureTable>,
}

impl Default for DocFields {
    fn default() -> Self {
        Self::new()
    }
}

impl DocFields {
    pub fn new() -> Self {
        DocFields { fields: Vec::new(), figures: Vec::new() }
    }
    /// `registerDocField(name, fn)`: the name is lower-cased; a repeated name replaces the earlier function.
    pub fn register_doc_field(&mut self, name: &str, f: impl Fn(&str) -> Option<String> + 'static) {
        let key = name.to_lowercase();
        if let Some(e) = self.fields.iter_mut().find(|(k, _)| *k == key) {
            e.1 = Box::new(f);
        } else {
            self.fields.push((key, Box::new(f)));
        }
    }
    /// `docFields()`: the registered names in registration order.
    pub fn doc_fields(&self) -> Vec<&str> {
        self.fields.iter().map(|(k, _)| k.as_str()).collect()
    }
    /// Call the field registered under `name` with its argument text.
    pub fn call(&self, name: &str, arg: &str) -> Option<String> {
        let key = name.to_lowercase();
        self.fields.iter().find(|(k, _)| *k == key).and_then(|(_, f)| f(arg))
    }
    /// `resetFigures()`: before a document is rendered again.
    pub fn reset_figures(&mut self) {
        self.figures.clear();
    }
    /// `noteFigures(head, lines)`.
    pub fn note_figures(&mut self, head: Vec<String>, lines: Vec<FigureLine>) {
        self.figures.push(FigureTable { head, lines });
    }
    /// `figureTables()`.
    pub fn figure_tables(&self) -> &[FigureTable] {
        &self.figures
    }
}

/// `mdEscape(v)`: line breaks to spaces, then a backslash before \ * _ ` | # [ ].
pub fn md_escape(v: &str) -> String {
    let s = v.replace("\r\n", " ").replace('\n', " ");
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '|' | '#' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `mdTable(head, rows)`: a Markdown table, cells escaped here, padded with a newline either side's blank line.
pub fn md_table(head: &[String], rows: &[Vec<String>]) -> String {
    let esc_row = |cells: &[String]| format!("| {} |", cells.join(" | "));
    let mut lines: Vec<String> = Vec::new();
    lines.push(esc_row(&head.iter().map(|h| md_escape(h)).collect::<Vec<_>>()));
    lines.push(esc_row(&head.iter().map(|_| "---".to_string()).collect::<Vec<_>>()));
    for r in rows {
        let cells: Vec<String> = (0..head.len()).map(|j| md_escape(r.get(j).map(String::as_str).unwrap_or(""))).collect();
        lines.push(esc_row(&cells));
    }
    format!("\n\n{}\n\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sha16(s: &str) -> String {
        let mut h = Sha256::new();
        h.update(s.as_bytes());
        let d = h.finalize();
        d.iter().take(8).map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn templates_and_tags_match_oracle() {
        // Node oracle values from app/doc-templates.js (2026-12-20).
        let tags = template_tags();
        assert_eq!(tags.len(), 5);
        let tags_json: Vec<J> = tags.iter().map(|(_, t)| t.to_json()).collect();
        assert_eq!(
            J::Array(tags_json),
            serde_json::json!([
                {"name":"Fire rating","kind":"integer","values":[0,20,30,45,60,90,120],"classes":[],"note":"Minutes"},
                {"name":"Door finish","kind":"text","values":["Paint grade","Oak veneer","Laminate","Factory primed"],"classes":["IfcDoor"],"note":""},
                {"name":"Hardware set","kind":"text","values":[],"classes":["IfcDoor"],"note":""},
                {"name":"Wall finish","kind":"text","values":["Paint","Tile","Wallpaper","Exposed"],"classes":["IfcWall"],"note":""},
                {"name":"Lining","kind":"text","values":["12.5 mm board","2 x 12.5 mm board","15 mm fire board","None"],"classes":["IfcWall"],"note":""}
            ])
        );
        let tpls = templates();
        let want = [
            (
                "doors",
                "sx.su889.tpl.doors",
                "sx.su889.trade.joinery",
                vec!["Door finish", "Fire rating", "Hardware set"],
                1081usize,
                "3ddc4436e22401bf",
                "# Doors and hardware\n\n**Projec",
            ),
            (
                "walls",
                "sx.su889.tpl.walls",
                "sx.su889.trade.finishes",
                vec!["Wall finish", "Lining", "Fire rating"],
                788,
                "dc15d00fe3a6d7ba",
                "# Walls, linings and finishes\n",
            ),
            (
                "working",
                "sx.su889.tpl.working",
                "sx.su889.trade.working",
                vec![],
                228,
                "f234a88e1f3682fd",
                "# Working drawing schedules: {",
            ),
            ("spec", "sx.su889.tpl.spec", "sx.su889.trade.working", vec![], 74, "ed4ba5a2094e0067", "# Specification: {{project}}\n\n"),
            (
                "clientpack",
                "sx.su889.tpl.clientpack",
                "sx.su889.trade.presentation",
                vec![],
                191,
                "9e73830f4ec31725",
                "# Client pack: {{project}}\n\nSt",
            ),
            (
                "stagereport",
                "sx.su889.tpl.stagereport",
                "sx.su889.trade.presentation",
                vec![],
                309,
                "408ec2a559e2df19",
                "# Stage report: {{project}}\n\nS",
            ),
            (
                "calcexample",
                "sx.su889.tpl.calcexample",
                "sx.su889.trade.working",
                vec![],
                1205,
                "f117b18c0e87faaf",
                "# Calculation example\n\n**Proje",
            ),
        ];
        assert_eq!(tpls.len(), want.len());
        for (t, (id, name, trade, tags, len, sha, head)) in tpls.iter().zip(want) {
            assert_eq!((t.id, t.name, t.trade), (id, name, trade));
            let names: Vec<&str> = t.tags.iter().map(|d| d.name).collect();
            assert_eq!(names, tags);
            assert_eq!(t.text.len(), len, "text length of {}", t.id);
            assert_eq!(sha16(t.text), sha, "text hash of {}", t.id);
            assert_eq!(t.text.get(..head.len()), Some(head));
        }
        let doors = &tpls[0];
        let miss = missing_tags(
            doors,
            &[
                TagDef { name: "fire rating", kind: "integer", values: vec![], classes: vec![], note: "" },
                TagDef { name: "Door finish", kind: "text", values: vec![], classes: vec![], note: "" },
            ],
        );
        assert_eq!(miss.iter().map(|d| d.name).collect::<Vec<_>>(), vec!["Hardware set"]);
        assert_eq!(missing_tags(&tpls[1], &[]).iter().map(|d| d.name).collect::<Vec<_>>(), vec!["Wall finish", "Lining", "Fire rating"]);
        let empty = Template { id: "x", name: "x", trade: "x", tags: vec![], text: "" };
        assert!(missing_tags(&empty, &[]).is_empty());
        assert_eq!(tag_def("fire").map(|t| t.name), Some("Fire rating"));
        assert!(tag_def("nope").is_none());
    }

    #[test]
    fn doc_fields_registry_and_markdown_helpers() {
        // Node oracle values from app/doc-fields.js (2026-12-20).
        let mut reg = DocFields::new();
        reg.register_doc_field("Foo", |a| Some(format!("got {a}")));
        reg.register_doc_field("BAR", |a| Some(format!("bar {a}")));
        assert_eq!(reg.doc_fields(), vec!["foo", "bar"]);
        assert_eq!(reg.call("foo", "x"), Some("got x".to_string()));
        assert_eq!(reg.call("bar", "y"), Some("bar y".to_string()));
        assert_eq!(reg.call("nope", "z"), None);
        // a repeated name replaces the function; a None result means "not available".
        reg.register_doc_field("FOO", |_| None);
        assert_eq!(reg.doc_fields(), vec!["foo", "bar"]);
        assert_eq!(reg.call("foo", "x"), None);

        reg.reset_figures();
        reg.note_figures(
            vec!["A".into(), "B".into()],
            vec![FigureLine {
                cells: vec!["1".into(), "2".into()],
                ids: vec!["i1".into(), "i2".into()],
                cell_ids: vec![None, Some(vec!["z".into()])],
            }],
        );
        let figs = reg.figure_tables();
        assert_eq!(figs.len(), 1);
        assert_eq!(figs[0].head, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(figs[0].lines[0].ids, vec!["i1".to_string(), "i2".to_string()]);
        assert_eq!(figs[0].lines[0].cell_ids[1], Some(vec!["z".to_string()]));
        reg.reset_figures();
        assert!(reg.figure_tables().is_empty());

        assert_eq!(md_escape("a*b_c`d|e#f[g]h"), "a\\*b\\_c\\`d\\|e\\#f\\[g\\]h");
        assert_eq!(md_escape("line1\nline2"), "line1 line2");
        assert_eq!(md_escape("x\\y"), "x\\\\y");
        assert_eq!(
            md_table(&["H1".into(), "H2".into()], &[vec!["a".into(), "b|c".into()], vec!["d".into(), String::new()]]),
            "\n\n| H1 | H2 |\n| --- | --- |\n| a | b\\|c |\n| d |  |\n\n"
        );
    }
}
