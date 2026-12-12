//! Layered configuration loader (Environment -> $PLUGIN_DATA/config.json).

use scm_sdk::{Secret, airs::scan::Region};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub const DEFAULT_HTTP_TIMEOUT_MS: u64 = 8_000;
pub const MAX_HTTP_TIMEOUT_MS: u64 = 12_000;
pub const MIN_HTTP_TIMEOUT_MS: u64 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailMode {
    #[default]
    Closed,
    Open,
}

impl FailMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "closed" => Some(Self::Closed),
            "open" => Some(Self::Open),
            _ => None,
        }
    }
}

/// On-disk JSON format stored in `$PLUGIN_DATA/config.json` (mode 0600).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_mode: Option<FailMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_timeout_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_alerts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_prompts: Option<bool>,
}

/// Resolved, validated runtime configuration.
pub struct Config {
    pub api_key: Secret,
    pub profile_name: String,
    pub endpoint: String,
    pub fail_mode: FailMode,
    pub http_timeout_ms: u64,
    pub show_alerts: bool,
    pub log_prompts: bool,
    pub data_dir: Option<PathBuf>,
    pub allow_loopback: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("api_key", &"[REDACTED]")
            .field("profile_name", &self.profile_name)
            .field("endpoint", &self.endpoint)
            .field("fail_mode", &self.fail_mode)
            .field("http_timeout_ms", &self.http_timeout_ms)
            .field("show_alerts", &self.show_alerts)
            .field("log_prompts", &self.log_prompts)
            .field("data_dir", &self.data_dir)
            .finish()
    }
}

#[derive(Debug)]
pub struct ConfigError {
    pub message: String,
    pub fail_mode: FailMode,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

pub fn default_fallback_data_dir() -> Option<PathBuf> {
    env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .or_else(|| env::var("USERPROFILE").ok().filter(|h| !h.trim().is_empty()))
        .map(|home| {
            PathBuf::from(home)
                .join(".gemini")
                .join("config")
                .join("plugin-data")
                .join("prisma-airs-guard")
        })
}

/// Determine the plugin's persistent data directory (`$PLUGIN_DATA` or fallback).
pub fn resolve_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = env::var("PLUGIN_DATA")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    default_fallback_data_dir()
}

pub fn config_file_path(data_dir: Option<&Path>) -> Option<PathBuf> {
    if let Ok(explicit) = env::var("AIRS_HOOK_CONFIG")
        && !explicit.trim().is_empty()
    {
        return Some(PathBuf::from(explicit));
    }
    if let Some(dir) = data_dir {
        let candidate = dir.join("config.json");
        if candidate.exists() {
            return Some(candidate);
        }
        if let Some(fallback_dir) = default_fallback_data_dir() {
            let fallback = fallback_dir.join("config.json");
            if fallback.exists() {
                return Some(fallback);
            }
        }
        return Some(candidate);
    }
    default_fallback_data_dir().map(|d| d.join("config.json"))
}

pub fn resolve_region_endpoint(region: &str) -> Option<&'static str> {
    match region.trim().to_ascii_lowercase().as_str() {
        "us" => Some(Region::Us.endpoint()),
        "eu" | "de" => Some(Region::Eu.endpoint()),
        "in" | "india" => Some(Region::India.endpoint()),
        "sg" | "singapore" => Some(Region::Singapore.endpoint()),
        _ => None,
    }
}

/// Resolve `FailMode` early so error handling respects user preference even when
/// full configuration fails to load.
pub fn resolve_early_fail_mode() -> FailMode {
    if let Ok(val) = env::var("AIRS_FAIL_MODE")
        && let Some(mode) = FailMode::parse(&val)
    {
        return mode;
    }
    let data_dir = resolve_data_dir();
    if let Some(path) = config_file_path(data_dir.as_deref())
        && let Ok(text) = fs::read_to_string(path)
        && let Ok(file_cfg) = serde_json::from_str::<FileConfig>(&text)
        && let Some(mode) = file_cfg.fail_mode
    {
        return mode;
    }
    FailMode::Closed
}

/// Load configuration with precedence: Environment Variables > `$PLUGIN_DATA/config.json`.
pub fn load_config() -> Result<Config, ConfigError> {
    let data_dir = resolve_data_dir();
    let cfg_path = config_file_path(data_dir.as_deref());
    let file_cfg = load_file_config(cfg_path.as_deref())?;

    let fail_mode = env::var("AIRS_FAIL_MODE")
        .ok()
        .and_then(|v| FailMode::parse(&v))
        .or(file_cfg.fail_mode)
        .unwrap_or(FailMode::Closed);

    let err = |msg: String| ConfigError {
        message: msg,
        fail_mode,
    };

    let raw_key = env_non_empty("PANW_AI_SEC_API_KEY")
        .or_else(|| env_non_empty("AIRS_API_KEY"))
        .or(file_cfg.api_key)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| {
            err(
                "PANW_AI_SEC_API_KEY is not configured (set env var or run `airs-hook --init`)"
                    .to_string(),
            )
        })?;

    let api_key = Secret::new(raw_key)
        .map_err(|_| err("invalid API key format (control characters or empty)".to_string()))?;

    let profile_name = env_non_empty("PANW_AI_SEC_PROFILE")
        .or_else(|| env_non_empty("AIRS_PROFILE_NAME"))
        .or(file_cfg.profile_name)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| {
            err(
                "PANW_AI_SEC_PROFILE is not configured (set profile NAME via env var or `airs-hook --init`)"
                    .to_string(),
            )
        })?;

    let endpoint = if let Some(url) = env_non_empty("PANW_AI_SEC_URL") {
        url
    } else if let Some(region) = env_non_empty("PANW_AI_SEC_REGION") {
        resolve_region_endpoint(&region)
            .ok_or_else(|| {
                err(format!(
                    "unsupported PANW_AI_SEC_REGION `{region}` (expected us, eu, in, sg)"
                ))
            })?
            .to_string()
    } else if let Some(url) = file_cfg.endpoint.filter(|v| !v.trim().is_empty()) {
        url
    } else if let Some(region) = file_cfg.region.filter(|v| !v.trim().is_empty()) {
        resolve_region_endpoint(&region)
            .ok_or_else(|| {
                err(format!(
                    "unsupported region `{region}` in config.json (expected us, eu, in, sg)"
                ))
            })?
            .to_string()
    } else {
        Region::Us.endpoint().to_string()
    };

    let http_timeout_ms = env_non_empty("AIRS_HTTP_TIMEOUT_MS")
        .and_then(|v| v.parse::<u64>().ok())
        .or(file_cfg.http_timeout_ms)
        .unwrap_or(DEFAULT_HTTP_TIMEOUT_MS)
        .clamp(MIN_HTTP_TIMEOUT_MS, MAX_HTTP_TIMEOUT_MS);

    let show_alerts = env_bool("AIRS_SHOW_ALERTS")
        .or(file_cfg.show_alerts)
        .unwrap_or(false);

    let log_prompts = env_bool("AIRS_LOG_PROMPTS")
        .or(file_cfg.log_prompts)
        .unwrap_or(false);

    let allow_loopback = env_bool("AIRS_ALLOW_LOOPBACK").unwrap_or(false);

    Ok(Config {
        api_key,
        profile_name,
        endpoint,
        fail_mode,
        http_timeout_ms,
        show_alerts,
        log_prompts,
        data_dir,
        allow_loopback,
    })
}

fn load_file_config(path: Option<&Path>) -> Result<FileConfig, ConfigError> {
    let Some(path) = path else {
        return Ok(FileConfig::default());
    };
    if !path.exists() {
        return Ok(FileConfig::default());
    }
    let content = fs::read_to_string(path).map_err(|e| ConfigError {
        message: format!("failed to read {}: {e}", path.display()),
        fail_mode: FailMode::Closed,
    })?;
    serde_json::from_str::<FileConfig>(&content).map_err(|e| ConfigError {
        message: format!("invalid JSON in {}: {e}", path.display()),
        fail_mode: FailMode::Closed,
    })
}

/// Write `config.json` with restrictive `0600` permissions on Unix.
pub fn write_config_file(path: &Path, cfg: &FileConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let serialized = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(serialized.as_bytes())?;
        file.write_all(b"\n")?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    #[cfg(not(unix))]
    {
        fs::write(path, format!("{serialized}\n"))?;
    }

    Ok(())
}

fn env_non_empty(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn env_bool(key: &str) -> Option<bool> {
    let val = env::var(key).ok()?;
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_endpoints_map_correctly() {
        assert_eq!(
            resolve_region_endpoint("us"),
            Some("https://service.api.aisecurity.paloaltonetworks.com")
        );
        assert_eq!(
            resolve_region_endpoint("EU"),
            Some("https://service-de.api.aisecurity.paloaltonetworks.com")
        );
        assert_eq!(
            resolve_region_endpoint("in"),
            Some("https://service-in.api.aisecurity.paloaltonetworks.com")
        );
        assert_eq!(
            resolve_region_endpoint("sg"),
            Some("https://service-sg.api.aisecurity.paloaltonetworks.com")
        );
        assert_eq!(resolve_region_endpoint("mars"), None);
    }

    #[test]
    fn fail_mode_parsing() {
        assert_eq!(FailMode::parse("closed"), Some(FailMode::Closed));
        assert_eq!(FailMode::parse("OPEN"), Some(FailMode::Open));
        assert_eq!(FailMode::parse("invalid"), None);
    }
}
