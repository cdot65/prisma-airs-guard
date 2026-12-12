//! Best-effort append-only JSONL audit logger (`$PLUGIN_DATA/audit.jsonl`).
//! Never logs raw prompt content unless `log_prompts` is explicitly enabled,
//! and never writes to `stdout`.

use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRecord<'a> {
    pub timestamp_ms: u128,
    pub conversation_id: &'a str,
    pub profile_name: &'a str,
    pub action: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub detected_categories: Vec<String>,
    pub decision: &'a str,
    pub latency_ms: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<&'a str>,
}

pub fn append_audit_record(data_dir: Option<&Path>, record: &AuditRecord<'_>) {
    let Some(dir) = data_dir else {
        return;
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let path = dir.join("audit.jsonl");
    let Ok(line) = serde_json::to_string(record) else {
        return;
    };

    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
    };

    #[cfg(not(unix))]
    let file = OpenOptions::new().create(true).append(true).open(path);

    if let Ok(mut f) = file {
        let _ = writeln!(f, "{line}");
    }
}

pub fn now_epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
