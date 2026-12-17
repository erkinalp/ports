//! `addon-job-worker.js`'s pure parts: the progress clamp/throttle, the error code/message rules and the stop flag
//! (the actual worker is the host page's module worker).

/// `+f || 0` clamped to 0..1.
pub fn clamp_progress(f: f64) -> f64 {
    let v = if f.is_nan() || f == 0.0 { 0.0 } else { f };
    v.clamp(0.0, 1.0)
}

/// Worker-to-page progress rule: at most every 50 ms unless the share is 1.
pub fn progress_due(now_ms: f64, last_ms: f64, f: f64) -> bool {
    f >= 1.0 || !(now_ms - last_ms < 50.0)
}

/// The error's code: its own code, else `cancelled` after Stop, else `job_failed`.
pub fn error_code(code: Option<&str>, cancelled: bool) -> String {
    match code {
        Some(c) if !c.is_empty() => c.to_string(),
        _ if cancelled => "cancelled".to_string(),
        _ => "job_failed".to_string(),
    }
}

/// The error's message, cut to 500 characters (code points, as JS `.slice(0, 500)` counts them).
pub fn error_message(message: &str) -> String {
    message.chars().take(500).collect()
}

/// A job's stop flag: `cancel()` sets it, `cancelled()` reads it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stop(bool);

impl Stop {
    pub fn cancel(&mut self) {
        self.0 = true;
    }
    pub fn cancelled(&self) -> bool {
        self.0
    }
}
