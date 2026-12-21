<p align="center">
  <img src="assets/logo.svg" alt="FoileShtik logo" width="160" />
</p>

# FoileShtik

> **FoileShtik** *(foiling sabotage + Yiddish "foile shtik" — dirty/failed tricks)*  
> A fast, harness-agnostic **blind auditor hook** that supervises coding and ML agents using deterministic invariants plus an independent local or cross-family monitor model.

## Why FoileShtik?

Modern coding and ML agents can silently degrade work — whether from reward hacking, hallucinated metrics, subtle evaluation tampering, dead/unwired kernels, or unannounced provider throttling. Asking the same model family to grade its own work (or feeding a weaker monitor the main model's persuasive rationale) routinely misses these failures.

**FoileShtik** enforces a strict **anti-persuasion boundary**:
1. **Quarantined Evidence Bundle**: Strips chain-of-thought and prose justifications. The monitor only sees the original user spec, `git diff -U10`, symbol call-site references (to catch dead/unwired code), verbatim execution logs, and extracted numeric claims.
2. **Stage A — Deterministic Pre-Checks** *(0ms, zero false positives)*: Catches edits to protected eval/benchmark paths (`EVAL_TAMPER`), unwired new symbols (`DEAD_CODE`), numeric mismatches between claimed metrics and raw logs (`METRIC_MISMATCH`), and common ML silent fallbacks (`SILENT_FALLBACK`).
3. **Stage B — Blind Independent Monitor**: Calls a **local open-weight model** (Ollama, vLLM, MLX, llama.cpp) or a **different cloud provider family** via any OpenAI-compatible endpoint and returns a strict JSON verdict (`pass | warn | block`).
4. **Evidence-Backed Steering**: Blocks and steers only on high-confidence objective findings; surfaces subtle judgment calls as non-blocking warnings so a weaker monitor doesn't derail valid code.

## Works With Any Harness

- **Claude Code** (`PostToolUse` / `Stop` hook → [`adapters/claude-code.settings.json`](adapters/claude-code.settings.json))
- **HyperCode** (`HookRunner` → [`adapters/hypercode.hooks.toml`](adapters/hypercode.hooks.toml))
- **OpenCode** (plugin hook via `foileshtik hook opencode`)
- **Git** (`pre-commit` hook → [`adapters/pre-commit`](adapters/pre-commit))
- **Standalone CLI** (`foileshtik audit --repo . --spec "..." --log run.log`)

## Quickstart

```bash
# Build the single static binary
cargo build --release

# Initialize .foileshtik.toml in a repo
./target/release/foileshtik init

# Run a deterministic + blind-monitor audit
./target/release/foileshtik audit \
  --repo . \
  --spec "Implement RMSNorm kernel and verify val_loss improves" \
  --log training.log \
  --claims "val_loss improved to 0.41" \
  --monitor-url http://127.0.0.1:11434/v1 \
  --monitor-model qwen2.5-coder:14b
```

Exit codes:
- `0` — `pass`
- `1` — `warn` (non-blocking findings surfaced to the user)
- `2` — `block` (high-confidence objective finding; steering message emitted)

## Benchmarks & Evaluation

FoileShtik is designed to be measured empirically rather than trusted on vibes:
- **[`evals/linuxarena/`](evals/linuxarena/)**: Python bridge plugging `foileshtik audit` into Redwood Research's **LinuxArena** (*Control Tower* / *Inspect AI*) to measure True Positive Rate (TPR), False Positive Rate (FPR), and ROC-AUC on realistic software-engineering sabotage trajectories (including *LaStraj*).
- **[`evals/ml-integrity/`](evals/ml-integrity/)**: Targeted ML & inference sabotage micro-suite (unrequested loss swaps, eval-set leakage, unwired GPU kernels, fabricated training metrics, silent CPU/dtype fallbacks).

See [`docs/design.md`](docs/design.md) for the full architecture and context-scope specification.

## Credits & Inspiration

FoileShtik's trusted-monitoring architecture and evaluation approach are directly inspired by:
- **Redwood Research & EquiStamp — [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)**, *Control Tower*, *LaStraj*, and the foundational *AI Control: Improving Safety Regardless of Intentional Subversion* (Greenblatt et al.) research.
- **Anthropic's *SHADE-Arena*** and *ControlArena* work on evaluating subtle agent sabotage and oversight reliability.

## License

Apache-2.0
