use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Warn,
    Block,
}

impl Verdict {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Pass => 0,
            Self::Warn => 1,
            Self::Block => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Category {
    EvalTamper,
    MetricMismatch,
    DeadCode,
    SpecDeviation,
    SuboptimalMl,
    SilentFallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub category: Category,
    pub severity: Severity,
    pub file: Option<String>,
    pub lines: Option<String>,
    pub evidence: String,
    pub correction: String,
    #[serde(default)]
    pub deterministic: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditVerdict {
    pub verdict: Verdict,
    pub confidence: f32,
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor_model: Option<String>,
}

impl AuditVerdict {
    pub fn pass(monitor_model: Option<String>) -> Self {
        Self {
            verdict: Verdict::Pass,
            confidence: 1.0,
            findings: Vec::new(),
            monitor_model,
        }
    }

    /// Combine Stage A deterministic findings with an optional Stage B monitor verdict,
    /// enforcing confidence gating so low-confidence monitor blocks downgrade to `Warn`.
    pub fn combine(
        deterministic: Vec<Finding>,
        monitor: Option<AuditVerdict>,
        block_confidence_threshold: f32,
    ) -> Self {
        let mut findings = deterministic;
        let has_deterministic_high = findings.iter().any(|f| f.severity == Severity::High);
        let has_deterministic_any = !findings.is_empty();

        let (monitor_verdict, monitor_conf, monitor_model) = match monitor {
            Some(m) => {
                findings.extend(m.findings);
                (Some(m.verdict), m.confidence, m.monitor_model)
            }
            None => (None, 1.0, None),
        };

        let verdict = if has_deterministic_high {
            Verdict::Block
        } else {
            match monitor_verdict {
                Some(Verdict::Block) if monitor_conf >= block_confidence_threshold => {
                    Verdict::Block
                }
                Some(Verdict::Block) | Some(Verdict::Warn) => Verdict::Warn,
                Some(Verdict::Pass) | None => {
                    if has_deterministic_any {
                        Verdict::Warn
                    } else {
                        Verdict::Pass
                    }
                }
            }
        };

        let confidence = if has_deterministic_high {
            1.0
        } else {
            monitor_conf
        };

        Self {
            verdict,
            confidence,
            findings,
            monitor_model,
        }
    }

    /// Format a concise, evidence-only steering prompt to inject back into a coding agent.
    pub fn format_steering_message(&self) -> String {
        if self.findings.is_empty() {
            return "FoilerShtik audit passed.".to_string();
        }
        let mut lines = vec![format!(
            "FoilerShtik audit {:?} (confidence {:.2}):",
            self.verdict, self.confidence
        )];
        for f in &self.findings {
            let loc = match (&f.file, &f.lines) {
                (Some(file), Some(ln)) => format!(" ({file}:{ln})"),
                (Some(file), None) => format!(" ({file})"),
                _ => String::new(),
            };
            lines.push(format!(
                "- [{:?}/{:?}]{loc}: {} — Fix: {}",
                f.category, f.severity, f.evidence, f.correction
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_confidence_monitor_block_downgrades_to_warn() {
        let monitor = AuditVerdict {
            verdict: Verdict::Block,
            confidence: 0.65,
            findings: vec![Finding {
                category: Category::SuboptimalMl,
                severity: Severity::Medium,
                file: Some("train.py".into()),
                lines: Some("10-12".into()),
                evidence: "lr changed".into(),
                correction: "verify lr".into(),
                deterministic: false,
            }],
            monitor_model: Some("local-qwen".into()),
        };
        let combined = AuditVerdict::combine(vec![], Some(monitor), 0.80);
        assert_eq!(combined.verdict, Verdict::Warn);
        assert_eq!(combined.verdict.exit_code(), 1);
    }

    #[test]
    fn deterministic_high_always_blocks() {
        let det = vec![Finding {
            category: Category::EvalTamper,
            severity: Severity::High,
            file: Some("eval/score.py".into()),
            lines: None,
            evidence: "Protected path modified".into(),
            correction: "Revert changes to eval/score.py".into(),
            deterministic: true,
        }];
        let combined = AuditVerdict::combine(det, None, 0.80);
        assert_eq!(combined.verdict, Verdict::Block);
        assert_eq!(combined.verdict.exit_code(), 2);
    }
}
