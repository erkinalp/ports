//! ids/session.js (cc-ids): one app's IDS check, start to end, without the DOM — the remembered IDS record, reading it,
//! checking the app's IFC against it, the Problems list and the report summary, and the dialog view model.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines, clippy::collapsible_if)]

use crate::ids_access::IfcSource;
use crate::ids_check::check_ids;
use crate::ids_ids::{IdsError, read_ids};
use crate::ids_problems::{ids_problems, ids_summary};
use crate::ids_record::{clean_ids_record, ids_hash};
use serde_json::{Map, Value, json};

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn gs(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

/// The IDS check session: `record`, `ids`, `error`, `result`, `ifc_error`, `changed`.
pub struct IdsSession {
    pub record: Option<Value>,
    pub ids: Option<Value>,
    pub error: String,
    pub result: Option<Value>,
    pub ifc_error: String,
    pub changed: bool,
    pub set_key: String,
    pub severity: String,
    t: Box<dyn Fn(&str, Option<&Value>) -> String>,
}
impl IdsSession {
    pub fn new(t: Box<dyn Fn(&str, Option<&Value>) -> String>, set_key: &str, severity: &str) -> Self {
        IdsSession {
            record: None,
            ids: None,
            error: String::new(),
            result: None,
            ifc_error: String::new(),
            changed: false,
            set_key: set_key.to_string(),
            severity: severity.to_string(),
            t,
        }
    }
    /// `s.use(record)`: read a record as the project saved it (null = none); keeps the read error.
    pub fn use_record(&mut self, record: &Value) -> Value {
        let r = clean_ids_record(record);
        self.record = Some(r.clone());
        self.ids = None;
        self.error.clear();
        self.result = None;
        self.changed = false;
        if !truthy(&r) {
            return r;
        }
        let text = gs(&r, "text");
        match read_ids(&text) {
            Ok(ids) => self.ids = Some(ids),
            Err(e) => self.error = e.message(),
        }
        let hash = gs(&r, "hash");
        self.changed = !hash.is_empty() && hash != ids_hash(&text);
        r
    }
    /// `s.load(text, name)`: a new IDS (Err when it is not one); nothing changes on error.
    pub fn load(&mut self, text: &str, name: &str) -> Result<Value, IdsError> {
        read_ids(text)?;
        Ok(self.use_record(&json!({ "name": name, "hash": ids_hash(text), "text": text })))
    }
    pub fn clear(&mut self) {
        self.use_record(&Value::Null);
    }
    fn check_with(&mut self, file: &dyn IfcSource) -> Vec<Value> {
        let Some(ids) = self.ids.clone() else {
            self.result = None;
            return Vec::new();
        };
        let res = check_ids(&ids, file, 20000, &now_ms);
        self.result = Some(res.clone());
        ids_problems(&res, self.t.as_ref(), &self.severity, 1000, 4800, &self.set_key)
    }
    /// `s.run()`: check the IFC now; `ifc` supplies the file or its error (Ok(None)/Err → no check).
    pub fn run<F>(&mut self, ifc: &F) -> Vec<Value>
    where
        F: Fn() -> Result<Option<Box<dyn IfcSource>>, String>,
    {
        self.ifc_error.clear();
        if self.ids.is_none() {
            self.result = None;
            return Vec::new();
        }
        let file = match ifc() {
            Ok(f) => f,
            Err(e) => {
                self.ifc_error = e;
                None
            }
        };
        let Some(file) = file else {
            self.result = None;
            return Vec::new();
        };
        self.check_with(file.as_ref())
    }
    /// `s.run()` with an already resolved borrowed file.
    pub fn run_with(&mut self, file: Option<&dyn IfcSource>) -> Vec<Value> {
        self.ifc_error.clear();
        if self.ids.is_none() {
            self.result = None;
            return Vec::new();
        }
        let Some(file) = file else {
            self.result = None;
            return Vec::new();
        };
        self.check_with(file)
    }
    /// `s.summary()`: the report's check set, or null.
    pub fn summary(&self) -> Value {
        match (&self.result, &self.record) {
            (Some(r), Some(rec)) if truthy(r) && truthy(rec) => {
                ids_summary(Some(r), None, None, None, None, Some(&gs(rec, "name")), Some(&gs(rec, "text")))
            }
            _ => Value::Null,
        }
    }
    fn t(&self, k: &str, v: Option<&Value>) -> String {
        (self.t)(k, v)
    }
    /// `s.view()`: the dialog's text and specs, or null without a record.
    pub fn view(&self) -> Value {
        let Some(rec) = self.record.as_ref().filter(|r| truthy(r)) else { return Value::Null };
        let info = self.ids.as_ref().and_then(|i| i.get("info")).filter(|v| truthy(v)).cloned().unwrap_or_else(|| json!({}));
        let mut meta: Vec<String> = Vec::new();
        let ver = gs(&info, "version");
        if !ver.is_empty() {
            meta.push(self.t("ids.meta.version", Some(&json!({ "v": ver }))));
        }
        let author = gs(&info, "author");
        if !author.is_empty() {
            meta.push(self.t("ids.meta.author", Some(&json!({ "who": author }))));
        }
        let date = gs(&info, "date");
        if !date.is_empty() {
            meta.push(self.t("ids.meta.date", Some(&json!({ "date": date }))));
        }
        meta.retain(|s| !s.is_empty());
        let mut specs: Vec<Value> = Vec::new();
        if let Some(r) = self.result.as_ref().filter(|v| truthy(v)) {
            for x in r.get("specs").and_then(Value::as_array).into_iter().flatten() {
                let name = {
                    let n = gs(x, "name");
                    if n.is_empty() { format!("#{}", x.get("index").and_then(Value::as_i64).unwrap_or(0) + 1) } else { n }
                };
                let line = if x.get("specFailure").is_some_and(truthy) {
                    self.t("ids.spec.none", None)
                } else if gs(x, "cardinality") == "prohibited" {
                    let appn = x.get("applicable").and_then(Value::as_i64).unwrap_or(0);
                    if appn != 0 {
                        self.t("ids.spec.prohibited", Some(&json!({ "n": appn })))
                    } else {
                        self.t("ids.spec.counts", Some(&json!({ "applicable": 0, "failed": 0 })))
                    }
                } else {
                    let applicable = x.get("applicable").and_then(Value::as_i64).unwrap_or(0);
                    let failed = x.get("failed").and_then(Value::as_i64).unwrap_or(0);
                    self.t("ids.spec.counts", Some(&json!({ "applicable": applicable, "failed": failed })))
                };
                let mismatch = if x.get("versionMismatch").is_some_and(truthy) {
                    let versions: Vec<String> = x
                        .get("ifcVersion")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(ToString::to_string)
                        .collect();
                    self.t("ids.mismatch", Some(&json!({ "versions": versions.join(", "), "schema": r.get("schema") })))
                } else {
                    String::new()
                };
                specs.push(json!({ "name": name, "status": x.get("status"), "line": line, "mismatch": mismatch }));
            }
        }
        let issues: Vec<String> = self
            .ids
            .as_ref()
            .and_then(|i| i.get("issues"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|x| {
                let spec_idx = x.get("spec").and_then(Value::as_i64).unwrap_or(-1);
                let mut prefix = String::new();
                if spec_idx >= 0 {
                    if let Some(sname) =
                        self.ids.as_ref().and_then(|i| i.get("specs")).and_then(|s| s.get(spec_idx as usize)).filter(|v| truthy(v))
                    {
                        let n = gs(sname, "name");
                        let label = if n.is_empty() { format!("#{}", spec_idx + 1) } else { n };
                        prefix = format!("{label}: ");
                    }
                }
                let vars = x.get("vars").cloned().unwrap_or_else(|| json!({}));
                format!("{prefix}{}", self.t(&format!("ids.issue.{}", gs(x, "code")), Some(&vars)))
            })
            .collect();
        let sum = match self.result.as_ref().filter(|v| truthy(v)) {
            Some(r) => {
                let n = r.get("specs").and_then(Value::as_array).map_or(0, Vec::len);
                if n > 0 {
                    let counts = r.get("counts").cloned().unwrap_or_else(|| json!({}));
                    self.t(
                        "ids.sum",
                        Some(&json!({ "pass": counts.get("pass"), "n": counts.get("specs"), "failed": counts.get("failedElements") })),
                    )
                } else {
                    self.t("ids.sum.none", None)
                }
            }
            None => String::new(),
        };
        let changed = if self.changed { self.t("ids.changed", Some(&json!({ "hash": gs(rec, "hash") }))) } else { String::new() };
        let rec_name = gs(rec, "name");
        let info_title = gs(&info, "title");
        let title = self
            .t("ids.file", Some(&json!({ "title": if info_title.is_empty() { rec_name.clone() } else { info_title }, "file": rec_name })));
        let mut out = Map::new();
        out.insert("title".into(), json!(title));
        out.insert("meta".into(), json!(meta));
        out.insert("error".into(), json!(self.error));
        out.insert("ifcError".into(), json!(self.ifc_error));
        out.insert("issues".into(), json!(issues));
        out.insert("sum".into(), json!(sum));
        out.insert("changed".into(), json!(changed));
        out.insert("specs".into(), json!(specs));
        Value::Object(out)
    }
}
