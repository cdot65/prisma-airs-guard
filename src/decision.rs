//! Verdict enforcement and fail-closed/fail-open decision logic.

use crate::{config::FailMode, protocol::PreInvocationOutput, scanner::ScanVerdict};

/// Translate a Prisma AIRS [`ScanVerdict`] into an Antigravity [`PreInvocationOutput`].
pub fn evaluate_verdict(
    verdict: &ScanVerdict,
    fail_mode: FailMode,
    show_alerts: bool,
) -> PreInvocationOutput {
    let action = verdict.action.trim().to_ascii_lowercase();

    match action.as_str() {
        "block" => {
            let detail = if verdict.detected_categories.is_empty() {
                String::new()
            } else {
                format!(" [{}]", verdict.detected_categories.join(", "))
            };
            let scan_id = if verdict.scan_id.is_empty() {
                "unknown"
            } else {
                &verdict.scan_id
            };
            PreInvocationOutput::terminate(format!(
                "Prompt blocked by Prisma AIRS{detail} (profile: {}, scan_id: {scan_id}).",
                verdict.profile_name
            ))
        }
        "allow" | "alert" => {
            if verdict.timed_out {
                return evaluate_error(
                    &format!(
                        "Prisma AIRS inline scan timed out (profile: {}, scan_id: {})",
                        verdict.profile_name, verdict.scan_id
                    ),
                    fail_mode,
                );
            }
            if verdict.service_error {
                return evaluate_error(
                    &format!(
                        "Prisma AIRS returned an evaluation error (profile: {}, scan_id: {})",
                        verdict.profile_name, verdict.scan_id
                    ),
                    fail_mode,
                );
            }
            if show_alerts
                && (action == "alert"
                    || !verdict.detected_categories.is_empty()
                    || verdict.category.eq_ignore_ascii_case("malicious"))
            {
                let detail = if verdict.detected_categories.is_empty() {
                    String::new()
                } else {
                    format!(" `{}`", verdict.detected_categories.join(", "))
                };
                return PreInvocationOutput::alert(format!(
                    "> **Prisma AIRS Alert**{detail} — allowed by profile `{}` (`scan_id: {}`).",
                    verdict.profile_name, verdict.scan_id
                ));
            }
            PreInvocationOutput::allow()
        }
        other => {
            // Unfamiliar actions require an explicit decision (scm-sdk contract).
            evaluate_error(
                &format!(
                    "unrecognized Prisma AIRS action `{other}` (profile: {}, scan_id: {})",
                    verdict.profile_name, verdict.scan_id
                ),
                fail_mode,
            )
        }
    }
}

/// Apply the configured failure posture (`closed` vs `open`) when scanning cannot complete.
pub fn evaluate_error(reason: &str, fail_mode: FailMode) -> PreInvocationOutput {
    match fail_mode {
        FailMode::Closed => PreInvocationOutput::terminate(format!(
            "Prompt blocked (Prisma AIRS fail-closed): {reason}."
        )),
        FailMode::Open => PreInvocationOutput::allow(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_verdict(action: &str) -> ScanVerdict {
        ScanVerdict {
            action: action.to_string(),
            category: "benign".to_string(),
            scan_id: "scan-abc".to_string(),
            report_id: "rep-123".to_string(),
            profile_name: "prod-guard".to_string(),
            detected_categories: Vec::new(),
            timed_out: false,
            service_error: false,
        }
    }

    #[test]
    fn block_verdict_terminates_with_detectors_and_scan_id() {
        let mut v = sample_verdict("block");
        v.category = "malicious".to_string();
        v.detected_categories = vec!["injection".to_string(), "dlp".to_string()];

        let out = evaluate_verdict(&v, FailMode::Closed, false);
        assert_eq!(out.termination_behavior.as_deref(), Some("terminate"));
        let json = out.to_json_line();
        assert!(json.contains("[injection, dlp]"));
        assert!(json.contains("profile: prod-guard"));
        assert!(json.contains("scan_id: scan-abc"));
    }

    #[test]
    fn allow_verdict_returns_empty_object() {
        let v = sample_verdict("allow");
        assert_eq!(
            evaluate_verdict(&v, FailMode::Closed, false),
            PreInvocationOutput::allow()
        );
    }

    #[test]
    fn allow_with_alert_detectors_shows_markdown_when_enabled() {
        let mut v = sample_verdict("allow");
        v.detected_categories = vec!["url_cats".to_string()];

        let out = evaluate_verdict(&v, FailMode::Closed, true);
        assert!(out.termination_behavior.is_none());
        assert!(out.to_json_line().contains("user_markdown"));
        assert!(out.to_json_line().contains("url_cats"));
    }

    #[test]
    fn unrecognized_action_respects_fail_mode() {
        let v = sample_verdict("quarantine_future");
        assert_eq!(
            evaluate_verdict(&v, FailMode::Closed, false)
                .termination_behavior
                .as_deref(),
            Some("terminate")
        );
        assert_eq!(
            evaluate_verdict(&v, FailMode::Open, false),
            PreInvocationOutput::allow()
        );
    }

    #[test]
    fn error_respects_fail_mode() {
        assert_eq!(
            evaluate_error("timeout", FailMode::Closed)
                .termination_behavior
                .as_deref(),
            Some("terminate")
        );
        assert_eq!(
            evaluate_error("timeout", FailMode::Open),
            PreInvocationOutput::allow()
        );
    }
}
