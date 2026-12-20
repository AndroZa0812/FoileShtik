use crate::verdict::{AuditVerdict, Verdict};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Normalized hook input extracted from Claude Code, HyperCode, OpenCode, or Git.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HarnessHookInput {
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    #[serde(default)]
    pub spec: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub last_assistant_message: Option<String>,
    #[serde(default)]
    pub log_path: Option<PathBuf>,
    #[serde(default)]
    pub raw_logs: Option<String>,
}

/// Claude Code `Stop` / `PostToolUse` hook response JSON.
#[derive(Debug, Serialize)]
pub struct ClaudeCodeHookOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl ClaudeCodeHookOutput {
    pub fn from_verdict(verdict: &AuditVerdict) -> Self {
        match verdict.verdict {
            Verdict::Block => Self {
                decision: Some("block".into()),
                reason: Some(verdict.format_steering_message()),
            },
            Verdict::Warn => Self {
                decision: None,
                reason: Some(verdict.format_steering_message()),
            },
            Verdict::Pass => Self {
                decision: None,
                reason: None,
            },
        }
    }
}

/// HyperCode / OpenCode generic hook response JSON.
#[derive(Debug, Serialize)]
pub struct GenericHookOutput {
    pub verdict: Verdict,
    pub confidence: f32,
    pub steer_message: Option<String>,
    pub findings_count: usize,
}

impl GenericHookOutput {
    pub fn from_verdict(verdict: &AuditVerdict) -> Self {
        let steer_message = match verdict.verdict {
            Verdict::Block | Verdict::Warn => Some(verdict.format_steering_message()),
            Verdict::Pass => None,
        };
        Self {
            verdict: verdict.verdict,
            confidence: verdict.confidence,
            steer_message,
            findings_count: verdict.findings.len(),
        }
    }
}
