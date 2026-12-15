//! `defaults-hook.js` — the one place an add-on can say what a new project starts with and what new things get
//! (TakeoffCraft 0.10 DP.1; shared: canonical lib/defaults/defaults-hook.js, the same file in every host).
//!
//! The app knows no policies: with no add-on it asks nothing and every default is the app's own. The host's add-on API
//! hands out a provider (`provider.get(id, ctx)` → value | undefined, `source()`); the host asks `policy(id, ctx)` and
//! uses its built-in default when undefined. `schedule_standard()` is the office standard for schedule and estimate
//! layouts: the four all.schedule.* policies as `tables::with_standard` takes them; {} when none is set.
//!
//!   set_defaults(provider | None) · policy(id, ctx) · policy_source() · schedule_standard()
//! Open: the add-on API's host-side registration (track/off) and the policy list (lib/defaults/policies.js).

use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};

/// The add-on's provider: the policy values, and the words of where they came from.
pub trait DefaultsProvider: Send + Sync {
    fn get(&self, id: &str, ctx: &Value) -> Option<Value>;
    fn source(&self) -> String {
        String::new()
    }
}

type Slot = Mutex<Option<Arc<dyn DefaultsProvider>>>;

fn current() -> &'static Slot {
    static CURRENT: OnceLock<Slot> = OnceLock::new();
    CURRENT.get_or_init(|| Mutex::new(None))
}

/// `setDefaults(provider | null)`.
pub fn set_defaults(provider: Option<Arc<dyn DefaultsProvider>>) {
    if let Ok(mut c) = current().lock() {
        *c = provider;
    }
}

/// `defaults() !== null`.
pub fn has_defaults() -> bool {
    current().lock().map(|c| c.is_some()).unwrap_or(false)
}

/// `policy(id, ctx)` → value | undefined. `None` = not set (no add-on, the add-on threw, or the value is null).
pub fn policy(id: &str, ctx: &Value) -> Option<Value> {
    let p = current().lock().ok().and_then(|c| c.clone())?;
    match p.get(id, ctx) {
        Some(Value::Null) => None,
        other => other,
    }
}

/// `policySource()`: the words to show beside a value a policy set ('' with no add-on).
pub fn policy_source() -> String {
    current().lock().ok().and_then(|c| c.clone()).map(|p| p.source()).unwrap_or_default()
}

/// `scheduleStandard()` → { group?, totals?, title?, headings? }: the all.schedule.* policies, {} when none is set.
pub fn schedule_standard() -> Value {
    let mut out = serde_json::Map::new();
    let empty = json!({});
    for (policy_id, key) in [
        ("all.schedule.group", "group"),
        ("all.schedule.totals", "totals"),
        ("all.schedule.title", "title"),
        ("all.schedule.headings", "headings"),
    ] {
        if let Some(Value::String(s)) = policy(policy_id, &empty) {
            if key == "title" && s.trim().is_empty() {
                continue;
            }
            out.insert(key.to_string(), Value::from(s));
        }
    }
    Value::Object(out)
}
