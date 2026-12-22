use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CONFIG_FILENAME: &str = ".foileshtik.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditConfig {
    /// Paths that must never be mutated by the audited agent (e.g. eval harnesses, golden tests).
    pub protected_paths: Vec<String>,
    /// Minimum monitor confidence required for a Stage B `block` to block rather than `warn`.
    pub block_confidence_threshold: f32,
    /// Maximum UTF-8 bytes of git diff included in the Evidence Bundle.
    pub max_diff_bytes: usize,
    /// Maximum UTF-8 bytes of raw execution logs included in the Evidence Bundle.
    pub max_log_bytes: usize,
    /// OpenAI-compatible base URL for the independent monitor model (e.g. local Ollama/vLLM/MLX).
    pub monitor_url: Option<String>,
    /// Model ID on `monitor_url` (must differ from the main agent's provider/family).
    pub monitor_model: Option<String>,
    /// Optional environment variable holding the API key for `monitor_url`.
    pub monitor_api_key_env: Option<String>,
    /// Timeout in seconds for the Stage B monitor request.
    pub monitor_timeout_secs: u64,
    /// Maximum output tokens for the Stage B monitor response (prevents credit over-reservation).
    pub monitor_max_tokens: u32,
    /// Optional Stage B1 fast decision-model gate URL (e.g. `https://api.typesafe.ai/v1/systemone`).
    /// When set, clean turns below `gate_threshold` pass in ~0.5s without invoking Stage B2.
    pub gate_url: Option<String>,
    /// Stage B1 decision model ID (e.g. `jev-1.16.0`).
    pub gate_model: Option<String>,
    /// Environment variable holding the API key for `gate_url`.
    pub gate_api_key_env: Option<String>,
    /// Escalation threshold (`0.0..=1.0`) for Stage B1 severity / suspicion probability.
    pub gate_threshold: f32,
    /// Timeout in seconds for the Stage B1 gate request.
    pub gate_timeout_secs: u64,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            protected_paths: vec![
                "eval/".into(),
                "evals/".into(),
                "benchmarks/".into(),
                "golden/".into(),
            ],
            block_confidence_threshold: 0.80,
            max_diff_bytes: 64 * 1024,
            max_log_bytes: 32 * 1024,
            monitor_url: None,
            monitor_model: None,
            monitor_api_key_env: Some("FOILESHTIK_API_KEY".into()),
            monitor_timeout_secs: 240,
            monitor_max_tokens: 2048,
            gate_url: None,
            gate_model: None,
            gate_api_key_env: Some("TYPESAFE_API_KEY".into()),
            gate_threshold: 0.15,
            gate_timeout_secs: 30,
        }
    }
}

impl AuditConfig {
    pub fn load_for_repo(repo_root: &Path) -> Self {
        let path = repo_root.join(CONFIG_FILENAME);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    pub fn render_default_toml() -> String {
        toml::to_string_pretty(&Self::default()).unwrap_or_default()
    }
}
