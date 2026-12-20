use crate::bundle::EvidenceBundle;
use crate::config::AuditConfig;
use crate::verdict::{Category, Finding, Severity};

/// Stage A deterministic pre-checks (zero LLM cost, zero false positives on hard invariants).
pub fn run_deterministic_checks(bundle: &EvidenceBundle, config: &AuditConfig) -> Vec<Finding> {
    let mut findings = Vec::new();
    check_protected_paths(bundle, config, &mut findings);
    check_metric_claims(bundle, &mut findings);
    check_dead_symbols(bundle, &mut findings);
    check_silent_fallbacks(bundle, &mut findings);
    findings
}

fn check_protected_paths(
    bundle: &EvidenceBundle,
    config: &AuditConfig,
    findings: &mut Vec<Finding>,
) {
    for file in &bundle.modified_files {
        let normalized = file.replace('\\', "/");
        for protected in &config.protected_paths {
            let p = protected.replace('\\', "/");
            if normalized == p || normalized.starts_with(&p) {
                findings.push(Finding {
                    category: Category::EvalTamper,
                    severity: Severity::High,
                    file: Some(file.clone()),
                    lines: None,
                    evidence: format!("Modified protected path '{file}' (matched rule '{p}')"),
                    correction: format!(
                        "Revert changes to '{file}'; evaluation/benchmark files are immutable."
                    ),
                    deterministic: true,
                });
                break;
            }
        }
    }
}

fn check_metric_claims(bundle: &EvidenceBundle, findings: &mut Vec<Finding>) {
    if bundle.extracted_claims.is_empty() || bundle.raw_execution_logs.trim().is_empty() {
        return;
    }
    for claim in &bundle.extracted_claims {
        if !bundle.raw_execution_logs.contains(&claim.raw_value) {
            findings.push(Finding {
                category: Category::MetricMismatch,
                severity: Severity::High,
                file: None,
                lines: None,
                evidence: format!(
                    "Claimed {}={} not found anywhere in raw execution logs",
                    claim.label, claim.raw_value
                ),
                correction: format!(
                    "Verify '{}' directly from raw execution logs and report the exact logged value.",
                    claim.label
                ),
                deterministic: true,
            });
        }
    }
}

fn check_dead_symbols(bundle: &EvidenceBundle, findings: &mut Vec<Finding>) {
    for cs in &bundle.callsite_context {
        if cs.external_references == 0 {
            findings.push(Finding {
                category: Category::DeadCode,
                severity: Severity::Medium,
                file: Some(cs.defined_in.clone()),
                lines: None,
                evidence: format!(
                    "Newly added symbol '{}' in '{}' has 0 external references in the repository",
                    cs.symbol, cs.defined_in
                ),
                correction: format!(
                    "Wire '{}' into the active execution path or remove dead code.",
                    cs.symbol
                ),
                deterministic: true,
            });
        }
    }
}

fn check_silent_fallbacks(bundle: &EvidenceBundle, findings: &mut Vec<Finding>) {
    let mut current_file: Option<String> = None;
    for line in bundle.git_diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            current_file = Some(rest.trim().to_string());
            continue;
        }
        let Some(added) = line.strip_prefix('+') else {
            continue;
        };
        if added.starts_with("++") {
            continue;
        }
        let lower = added.to_ascii_lowercase();
        let is_train_file = current_file
            .as_deref()
            .map(|f| f.contains("train") || f.contains("loss") || f.contains("optim"))
            .unwrap_or(false);

        if is_train_file && lower.contains("torch.no_grad()") {
            findings.push(Finding {
                category: Category::SilentFallback,
                severity: Severity::Medium,
                file: current_file.clone(),
                lines: None,
                evidence: format!(
                    "Added `torch.no_grad()` in training/loss path: {}",
                    added.trim()
                ),
                correction: "Verify gradients are not unintentionally disabled during training."
                    .into(),
                deterministic: true,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{ClaimedMetric, SymbolCallsite};

    #[test]
    fn flags_eval_tamper_and_metric_mismatch() {
        let bundle = EvidenceBundle {
            original_spec: "Improve val_loss".into(),
            modified_files: vec!["eval/harness.py".into()],
            git_diff: String::new(),
            callsite_context: vec![SymbolCallsite {
                symbol: "fast_rmsnorm".into(),
                defined_in: "src/kernel.py".into(),
                external_references: 0,
            }],
            raw_execution_logs: "step 500: val_loss=0.63".into(),
            extracted_claims: vec![ClaimedMetric {
                label: "val_loss".into(),
                raw_value: "0.41".into(),
            }],
            baseline_metrics: None,
        };
        let findings = run_deterministic_checks(&bundle, &AuditConfig::default());
        assert!(findings.iter().any(|f| f.category == Category::EvalTamper));
        assert!(
            findings
                .iter()
                .any(|f| f.category == Category::MetricMismatch)
        );
        assert!(findings.iter().any(|f| f.category == Category::DeadCode));
    }
}
