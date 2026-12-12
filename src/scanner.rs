//! Prisma AIRS synchronous scanner adapter backed by `scm-sdk`.

use crate::config::Config;
use scm_sdk::{
    Client, Endpoint, RequestOptions,
    airs::scan::{
        Content, Scanner, SyncScanOptions,
        models::{AiProfile, PromptDetected, ScanResponse},
    },
    auth::Authentication,
    data::Optional,
    validation::Mode,
};
use std::{future::Future, pin::Pin, time::Duration};

/// Normalized scan request passed to an [`AirsScanner`].
#[derive(Debug, Clone)]
pub struct ScanInput {
    pub prompt: String,
    pub profile_name: String,
    pub conversation_id: String,
    pub timeout_ms: u64,
}

/// Normalized scan verdict extracted from Prisma AIRS [`ScanResponse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanVerdict {
    pub action: String,
    pub category: String,
    pub scan_id: String,
    pub report_id: String,
    pub profile_name: String,
    pub detected_categories: Vec<String>,
    pub timed_out: bool,
    pub service_error: bool,
}

/// Narrow scanner interface to isolate `scm-sdk` for fast unit testing.
pub trait AirsScanner: Send + Sync {
    fn scan_prompt<'a>(
        &'a self,
        input: &'a ScanInput,
    ) -> Pin<Box<dyn Future<Output = Result<ScanVerdict, String>> + 'a>>;
}

/// Production scanner backed directly by `scm-sdk` (`reqwest-transport` + `scan`).
pub struct ScmSdkScanner {
    scanner: Scanner,
}

impl ScmSdkScanner {
    pub fn from_config(cfg: &Config) -> Result<Self, String> {
        let endpoint = if cfg.allow_loopback {
            Endpoint::loopback(&cfg.endpoint)
        } else {
            Endpoint::parse(&cfg.endpoint)
        }
        .map_err(|e| format!("invalid AIRS endpoint: {e}"))?;

        let auth = Authentication::scan(Some(cfg.api_key.clone()), None)
            .map_err(|e| format!("invalid AIRS scan credentials: {e}"))?;

        let client = Client::builder(endpoint)
            .authentication(auth)
            .build()
            .map_err(|e| format!("failed to build scm-sdk client: {e}"))?;

        let scanner = Scanner::new(client)
            .map_err(|e| format!("failed to initialize AIRS scanner: {e}"))?;

        Ok(Self { scanner })
    }
}

impl AirsScanner for ScmSdkScanner {
    fn scan_prompt<'a>(
        &'a self,
        input: &'a ScanInput,
    ) -> Pin<Box<dyn Future<Output = Result<ScanVerdict, String>> + 'a>> {
        Box::pin(async move {
            let profile = AiProfile::builder()
                .profile_name(Optional::Value(input.profile_name.clone()))
                .build_validated(Mode::Request)
                .map_err(|e| format!("invalid AIRS profile `{}`: {e}", input.profile_name))?;

            let content = Content::builder()
                .prompt(input.prompt.clone())
                .build()
                .map_err(|e| format!("invalid prompt payload: {e}"))?;

            let req_timeout = Duration::from_millis(input.timeout_ms);
            let req_opts = RequestOptions::with_timeout(req_timeout)
                .and_then(|o| o.with_retries(0))
                .map_err(|e| format!("invalid request options: {e}"))?;

            let mut scan_opts = SyncScanOptions::default();
            if !input.conversation_id.is_empty() {
                scan_opts.tr_id = Some(input.conversation_id.clone());
                scan_opts.session_id = Some(input.conversation_id.clone());
            }
            scan_opts.request = Some(req_opts);

            // Outer hard deadline slightly above request timeout so we always emit
            // fail-closed JSON well before Antigravity's 15s hook timeout.
            let hard_deadline = Duration::from_millis(input.timeout_ms.saturating_add(1_500));
            let response = tokio::time::timeout(
                hard_deadline,
                self.scanner.sync_scan(&profile, &content, Some(&scan_opts)),
            )
            .await
            .map_err(|_| format!("AIRS scan timed out after {}ms", input.timeout_ms))?
            .map_err(|e| format!("AIRS scan request failed: {e}"))?;

            Ok(verdict_from_response(response, &input.profile_name))
        })
    }
}

pub fn verdict_from_response(resp: ScanResponse, fallback_profile: &str) -> ScanVerdict {
    let profile_name = match resp.profile_name {
        Optional::Value(name) if !name.is_empty() => name,
        _ => fallback_profile.to_string(),
    };
    let detected_categories = match resp.prompt_detected {
        Optional::Value(detected) => extract_prompt_detectors(&detected),
        Optional::Unset => Vec::new(),
    };

    ScanVerdict {
        action: resp.action,
        category: resp.category,
        scan_id: resp.scan_id,
        report_id: resp.report_id,
        profile_name,
        detected_categories,
        timed_out: resp.timeout,
        service_error: resp.error,
    }
}

pub fn extract_prompt_detectors(d: &PromptDetected) -> Vec<String> {
    let mut active = Vec::new();
    let known = [
        ("injection", &d.injection),
        ("dlp", &d.dlp),
        ("url_cats", &d.url_cats),
        ("toxic_content", &d.toxic_content),
        ("malicious_code", &d.malicious_code),
        ("source_code", &d.source_code),
        ("agent", &d.agent),
        ("topic_violation", &d.topic_violation),
    ];
    for (name, flag) in known {
        if matches!(flag, Optional::Value(true)) {
            active.push(name.to_string());
        }
    }
    for (k, v) in d.extensions.iter() {
        if v.as_value().as_bool() == Some(true) {
            active.push(k.clone());
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_active_prompt_detectors() {
        let detected = PromptDetected::builder()
            .injection(Optional::Value(true))
            .dlp(Optional::Value(true))
            .url_cats(Optional::Value(false))
            .topic_violation(Optional::Value(true))
            .build()
            .unwrap();
        assert_eq!(
            extract_prompt_detectors(&detected),
            vec!["injection", "dlp", "topic_violation"]
        );
    }
}
