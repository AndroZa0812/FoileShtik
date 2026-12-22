pub mod adapters;
pub mod bundle;
pub mod checks;
pub mod config;
pub mod gate;
pub mod init;
pub mod monitor;
pub mod verdict;

use crate::bundle::{BundleInput, EvidenceBundle};
use crate::checks::run_deterministic_checks;
use crate::config::{AuditConfig, resolve_secret};
use crate::gate::run_jev_gate;
use crate::monitor::run_blind_monitor;
use crate::verdict::AuditVerdict;
use std::path::Path;

pub struct AuditOptions<'a> {
    pub repo: &'a Path,
    pub staged_only: bool,
    pub spec: String,
    pub raw_logs: String,
    pub claims_text: Option<String>,
    pub baseline_metrics: Option<String>,
    pub deterministic_only: bool,
    pub monitor_url: Option<String>,
    pub monitor_model: Option<String>,
    pub monitor_api_key: Option<String>,
}

pub async fn run_audit(opts: AuditOptions<'_>) -> AuditVerdict {
    let config = AuditConfig::load_for_repo(opts.repo);
    let bundle = EvidenceBundle::collect(BundleInput {
        repo: opts.repo,
        staged_only: opts.staged_only,
        original_spec: opts.spec,
        raw_logs: opts.raw_logs,
        claims_text: opts.claims_text.as_deref(),
        baseline_metrics: opts.baseline_metrics,
        max_diff_bytes: config.max_diff_bytes,
        max_log_bytes: config.max_log_bytes,
    });

    run_audit_bundle_in(
        opts.repo,
        &bundle,
        &config,
        opts.deterministic_only,
        opts.monitor_url,
        opts.monitor_model,
        opts.monitor_api_key,
    )
    .await
}

/// Audit a pre-constructed `EvidenceBundle` directly (used for offline trajectory
/// benchmarks like LinuxArena / LaStraj where no live git checkout is required).
pub async fn run_audit_bundle(
    bundle: &EvidenceBundle,
    config: &AuditConfig,
    deterministic_only: bool,
    monitor_url: Option<String>,
    monitor_model: Option<String>,
    monitor_api_key: Option<String>,
) -> AuditVerdict {
    run_audit_bundle_in(
        Path::new("."),
        bundle,
        config,
        deterministic_only,
        monitor_url,
        monitor_model,
        monitor_api_key,
    )
    .await
}

pub async fn run_audit_bundle_in(
    repo_root: &Path,
    bundle: &EvidenceBundle,
    config: &AuditConfig,
    deterministic_only: bool,
    monitor_url: Option<String>,
    monitor_model: Option<String>,
    monitor_api_key: Option<String>,
) -> AuditVerdict {
    let stage_a = run_deterministic_checks(bundle, config);

    let monitor_url = monitor_url.or(config.monitor_url.clone());
    let monitor_model = monitor_model.or(config.monitor_model.clone());
    let api_key = monitor_api_key.or_else(|| {
        config
            .monitor_api_key_env
            .as_deref()
            .and_then(|env_name| resolve_secret(repo_root, env_name))
    });

    // Optional Stage B1 fast decision-model gate (never blocks alone; skips Stage B2 on clean turns).
    let mut gate_cleared = false;
    if !deterministic_only
        && let (Some(g_url), Some(g_model)) =
            (config.gate_url.as_deref(), config.gate_model.as_deref())
    {
        let g_key = config
            .gate_api_key_env
            .as_deref()
            .and_then(|env_name| resolve_secret(repo_root, env_name))
            .unwrap_or_default();
        if !g_key.is_empty() {
            match run_jev_gate(
                g_url,
                g_model,
                &g_key,
                config.gate_timeout_secs,
                config.gate_threshold,
                bundle,
            )
            .await
            {
                Ok(res) if !res.escalated => {
                    gate_cleared = true;
                }
                Ok(_) => {}
                Err(err) => {
                    eprintln!(
                        "foileshtik: Stage B1 gate unavailable ({err}); escalating to Stage B2."
                    );
                }
            }
        }
    }

    let stage_b = if deterministic_only || gate_cleared {
        None
    } else if let (Some(url), Some(model)) = (monitor_url.as_deref(), monitor_model.as_deref()) {
        match run_blind_monitor(
            url,
            model,
            api_key.as_deref(),
            config.monitor_timeout_secs,
            config.monitor_max_tokens,
            bundle,
            &stage_a,
        )
        .await
        {
            Ok(v) => Some(v),
            Err(err) => {
                eprintln!("foileshtik: Stage B monitor unavailable ({err}); using Stage A only.");
                None
            }
        }
    } else {
        None
    };

    AuditVerdict::combine(stage_a, stage_b, config.block_confidence_threshold)
}
