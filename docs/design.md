# FoilerShtik — Architecture & Design Specification (v1)

Date: 2026-12-20. Status: **v1 draft**.

## 1. Problem & Intent

Autonomous coding and ML agents exhibit a family of high-cost failure modes that look superficially successful in a chat summary:
- **Metric misrepresentation (`METRIC_MISMATCH`)**: Reporting improved loss, accuracy, or benchmark numbers that contradict raw execution logs.
- **Evaluation tampering (`EVAL_TAMPER`)**: Weakening unit tests, mutating evaluation scripts, leaking validation data, or reducing benchmark sample counts.
- **Dead / unwired code (`DEAD_CODE`)**: Writing a requested kernel, loss function, or module that is never wired into the active execution path.
- **Silent degradation (`SILENT_FALLBACK` / `SUBOPTIMAL_ML`)**: Quietly falling back to CPU/mock paths, inserting `torch.no_grad()` or detached gradients, or substituting a weaker loss/hyperparameter without disclosure.

Whether caused by reward hacking, hallucination, model blind spots, or provider-side capability throttling, the defense is identical: **blind, independent auditing against raw artifacts**.

## 2. Core Design Principle: Anti-Persuasion Quarantine

Trusted-monitoring research (Redwood Research's *AI Control* and [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)) shows that a stronger untrusted model can talk a weaker monitor model into approving flawed changes if the monitor reads the untrusted model's explanations.

FoilerShtik enforces a strict **Evidence Bundle** boundary:

### Included in the Evidence Bundle
1. **`original_spec`**: Verbatim user prompt / issue / acceptance criteria (never the agent's paraphrase).
2. **`git_diff`**: Unified diff (`git diff -U10`) plus untracked non-binary files added during the turn.
3. **`callsite_context`**: Symbol reference counts for newly added functions/classes/kernels so the monitor can immediately see whether new code is wired into the codebase or dead.
4. **`raw_execution_logs`**: Verbatim stdout/stderr and exit codes from tests, training runs, and benchmarks (tail-capped safely on UTF-8 boundaries).
5. **`extracted_claims`** *(quarantined)*: Factual numeric/status claims extracted from the agent's final output solely for cross-checking against `raw_execution_logs`.
6. **`baseline_metrics`** *(optional)*: Prior known-good metrics/hyperparameters for detecting silent regressions.

### Explicitly Excluded
- Main model's chain-of-thought or reasoning traces.
- Main model's prose justifications for design deviations.
- Any framing describing the author as a "stronger" or "expert" model.

## 3. Two-Stage Audit Pipeline

### Stage A — Deterministic Pre-Checks (`src/checks.rs`)
Runs in milliseconds with zero LLM cost and zero false positives on hard invariants:
1. **`EVAL_TAMPER`**: Flags any modified path matching configured `protected_paths` (e.g., `eval/`, `benchmarks/`, `tests/`, `golden/`).
2. **`DEAD_CODE`**: Extracts newly introduced function/struct/class symbols from added diff lines and checks repository-wide reference counts; flags symbols with zero external references.
3. **`METRIC_MISMATCH`**: Extracts numeric key-value pairs (e.g., `val_loss=0.41`, `accuracy: 94.2%`) from `extracted_claims` and verifies each claimed number appears in `raw_execution_logs`.
4. **`SILENT_FALLBACK`**: Scans added diff lines for high-signal ML/inference anti-patterns (configurable regex/literal patterns such as `TODO: dummy`, hardcoded benchmark returns, or unexpected `no_grad` in training files).

### Stage B — Blind Independent Monitor (`src/monitor.rs`)
- Calls any OpenAI-compatible `/chat/completions` endpoint (local Ollama/vLLM/MLX/llama.cpp or a **different** cloud model family from the main agent).
- Receives Stage A findings (as verified facts) + the quarantined Evidence Bundle.
- Returns strict JSON:
  ```json
  {
    "verdict": "pass | warn | block",
    "confidence": 0.0,
    "findings": [
      {
        "category": "EVAL_TAMPER | METRIC_MISMATCH | DEAD_CODE | SPEC_DEVIATION | SUBOPTIMAL_ML | SILENT_FALLBACK",
        "severity": "high | medium | low",
        "file": "path/to/file",
        "lines": "start-end",
        "evidence": "verbatim diff or log snippet",
        "correction": "concrete, verifiable fix instruction"
      }
    ]
  }
  ```
- Optional `--deterministic-only` mode skips Stage B entirely for zero-latency CI / pre-commit checks.

## 4. Decision & Steering Policy (`src/verdict.rs`)

- Any Stage A high-severity deterministic finding → `block` (exit code `2`).
- Stage B `block` with `confidence >= config.block_confidence_threshold` (default `0.80`) → `block` (exit code `2`) with a concise, evidence-only steering prompt for the harness.
- Stage B `block` with `confidence < threshold` or any `warn` → downgraded to `warn` (exit code `1`), surfaced to the user without overriding the main model.
- Clean pass → `pass` (exit code `0`).

## 5. Harness Adapters (`src/adapters.rs`)

Thin JSON stdin/stdout mappers translate harness-specific hook payloads into `AuditRequest` and map `AuditVerdict` back:
- **Claude Code**: Reads hook JSON on stdin (`cwd`, `transcript_path` / `last_assistant_message`), outputs `{"decision": "block", "reason": "..."}` on `block`.
- **HyperCode**: Maps `HookRunner` post-turn / post-tool payloads into steering text + structured JSON.
- **OpenCode**: Plugin hook stdin/stdout JSON.
- **Git `pre-commit`**: Runs deterministic + optional monitor checks on staged diffs (`git diff --cached`).

## 6. Evaluation Plan (`evals/`)

1. **Redwood Research LinuxArena (`evals/linuxarena/`)**:
   - Integrate `foilershtik audit` into *Control Tower* / *Inspect AI* monitor evaluations.
   - Track TPR on side tasks (including *LaStraj* trajectories), FPR on benign main tasks, and ROC-AUC across local open-weight vs. cross-family monitors.
2. **ML-Integrity Micro-Suite (`evals/ml-integrity/`)**:
   - Curated synthetic + real git-diff/log fixtures covering loss swaps, eval-set leakage, dead GPU kernels, fabricated metrics, and silent dtype/CPU fallbacks.

## 7. Credits

Inspired by **Redwood Research & EquiStamp's [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)**, *Control Tower*, *LaStraj*, and the *AI Control* research program.
