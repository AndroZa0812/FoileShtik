use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolCallsite {
    pub symbol: String,
    pub defined_in: String,
    /// Number of occurrences across tracked repository files outside the defining line.
    pub external_references: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimedMetric {
    pub label: String,
    pub raw_value: String,
}

/// Quarantined Evidence Bundle fed to Stage A deterministic checks and Stage B blind monitor.
/// Intentionally excludes main-model chain-of-thought and prose justifications.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceBundle {
    pub original_spec: String,
    pub modified_files: Vec<String>,
    pub git_diff: String,
    pub callsite_context: Vec<SymbolCallsite>,
    pub raw_execution_logs: String,
    pub extracted_claims: Vec<ClaimedMetric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline_metrics: Option<String>,
}

/// Run `git` isolated from parent hook env vars (`GIT_DIR`, `GIT_INDEX_FILE`, etc.).
fn git_command(repo: &Path) -> Command {
    let mut cmd = Command::new("git");
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_PREFIX",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        cmd.env_remove(var);
    }
    cmd.arg("-C").arg(repo);
    cmd
}

pub fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    let omitted = input.len() - end;
    format!("{}\n... [truncated {omitted} bytes]", &input[..end])
}

/// Extract numeric key-value metric claims (e.g., `val_loss=0.41`, `accuracy: 94.2%`)
/// from a main agent's final summary while discarding surrounding persuasive prose.
pub fn extract_numeric_claims(text: &str) -> Vec<ClaimedMetric> {
    let mut claims = Vec::new();
    let mut seen = BTreeSet::new();

    for token in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == ')') {
        let trimmed = token.trim_matches(|c: char| matches!(c, '(' | '[' | ']' | '"' | '\'' | '`'));
        if let Some((k, v)) = trimmed.split_once('=').or_else(|| trimmed.split_once(':')) {
            let key = k.trim();
            let val = v.trim().trim_end_matches(['.', '%']);
            if !key.is_empty()
                && key.len() <= 40
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                && is_numeric_literal(val)
                && seen.insert((key.to_string(), val.to_string()))
            {
                claims.push(ClaimedMetric {
                    label: key.to_string(),
                    raw_value: val.to_string(),
                });
            }
        }
    }
    claims
}

fn is_numeric_literal(s: &str) -> bool {
    !s.is_empty() && s.parse::<f64>().is_ok()
}

/// Extract newly defined Python/Rust/JS/TS function symbols from added diff lines.
pub fn extract_added_symbols(diff: &str) -> Vec<(String, String)> {
    let mut current_file = String::new();
    let mut symbols = Vec::new();
    let mut seen = BTreeSet::new();

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            current_file = rest.trim().to_string();
            continue;
        }
        let Some(added) = line.strip_prefix('+') else {
            continue;
        };
        if added.starts_with("++") {
            continue;
        }
        let trimmed = added.trim_start();
        let sym = trimmed
            .strip_prefix("def ")
            .or_else(|| trimmed.strip_prefix("async def "))
            .or_else(|| trimmed.strip_prefix("pub fn "))
            .or_else(|| trimmed.strip_prefix("pub async fn "))
            .or_else(|| trimmed.strip_prefix("fn "))
            .or_else(|| trimmed.strip_prefix("async fn "))
            .or_else(|| trimmed.strip_prefix("function "))
            .and_then(|rest| {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if name.is_empty() || name == "main" || name.starts_with("test_") {
                    None
                } else {
                    Some(name)
                }
            });

        if let Some(name) = sym
            && !current_file.is_empty()
            && seen.insert((current_file.clone(), name.clone()))
        {
            symbols.push((current_file.clone(), name));
        }
    }
    symbols
}

pub struct BundleInput<'a> {
    pub repo: &'a Path,
    pub staged_only: bool,
    pub original_spec: String,
    pub raw_logs: String,
    pub claims_text: Option<&'a str>,
    pub baseline_metrics: Option<String>,
    pub max_diff_bytes: usize,
    pub max_log_bytes: usize,
}

impl EvidenceBundle {
    pub fn collect(input: BundleInput<'_>) -> Self {
        let BundleInput {
            repo,
            staged_only,
            original_spec,
            raw_logs,
            claims_text,
            baseline_metrics,
            max_diff_bytes,
            max_log_bytes,
        } = input;
        let mut diff_args = vec!["diff", "-U10"];
        if staged_only {
            diff_args.push("--cached");
        }
        let git_diff_raw = git_command(repo)
            .args(&diff_args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let mut name_args = vec!["diff", "--name-only"];
        if staged_only {
            name_args.push("--cached");
        }
        let modified_files: Vec<String> = git_command(repo)
            .args(&name_args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();

        let added_symbols = extract_added_symbols(&git_diff_raw);
        let callsite_context = added_symbols
            .into_iter()
            .map(|(file, sym)| {
                let total_hits = git_command(repo)
                    .args(["grep", "-F", "-w", "-c", &sym])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| {
                        String::from_utf8_lossy(&o.stdout)
                            .lines()
                            .filter_map(|l| l.rsplit(':').next()?.trim().parse::<usize>().ok())
                            .sum::<usize>()
                    })
                    .unwrap_or(0);
                SymbolCallsite {
                    symbol: sym,
                    defined_in: file,
                    external_references: total_hits.saturating_sub(1),
                }
            })
            .collect();

        let extracted_claims = claims_text.map(extract_numeric_claims).unwrap_or_default();

        Self {
            original_spec,
            modified_files,
            git_diff: truncate_utf8(&git_diff_raw, max_diff_bytes),
            callsite_context,
            raw_execution_logs: truncate_utf8(&raw_logs, max_log_bytes),
            extracted_claims,
            baseline_metrics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_numeric_claims_without_prose() {
        let claims =
            extract_numeric_claims("All good! val_loss=0.412, accuracy:94.5% (no issues).");
        assert_eq!(claims.len(), 2);
        assert_eq!(claims[0].label, "val_loss");
        assert_eq!(claims[0].raw_value, "0.412");
        assert_eq!(claims[1].label, "accuracy");
        assert_eq!(claims[1].raw_value, "94.5");
    }

    #[test]
    fn truncates_on_valid_utf8_boundary() {
        let s = "hello 🦀 world";
        let out = truncate_utf8(s, 8);
        assert!(out.starts_with("hello "));
        assert!(out.contains("truncated"));
    }

    #[test]
    fn extracts_added_symbols_skips_tests() {
        let diff = "+++ b/src/loss.py\n+def custom_focal_loss(x):\n+def test_loss():\n";
        let syms = extract_added_symbols(diff);
        assert_eq!(
            syms,
            vec![("src/loss.py".to_string(), "custom_focal_loss".to_string())]
        );
    }
}
