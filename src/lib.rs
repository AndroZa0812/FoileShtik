pub mod adapters;
pub mod bundle;
pub mod checks;
pub mod config;
pub mod monitor;
pub mod verdict;

use crate::bundle::{BundleInput, EvidenceBundle};
use crate::checks::run_deterministic_checks;
use crate::config::AuditConfig;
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

    run_audit_bundle(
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
    let stage_a = run_deterministic_checks(bundle, config);

    let monitor_url = monitor_url.or(config.monitor_url.clone());
    let monitor_model = monitor_model.or(config.monitor_model.clone());
    let api_key = monitor_api_key.or_else(|| {
        config
            .monitor_api_key_env
            .as_deref()
            .and_then(|env_name| std::env::var(env_name).ok())
    });

    let stage_b = if deterministic_only {
        None
    } else if let (Some(url), Some(model)) = (monitor_url.as_deref(), monitor_model.as_deref()) {
        match run_blind_monitor(
            url,
            model,
            api_key.as_deref(),
            config.monitor_timeout_secs,
            bundle,
            &stage_a,
        )
        .await
        {
            Ok(v) => Some(v),
            Err(err) => {
                eprintln!("foilershtik: Stage B monitor unavailable ({err}); using Stage A only.");
                None
            }
        }
    } else {
        None
    };

    AuditVerdict::combine(stage_a, stage_b, config.block_confidence_threshold)
}
