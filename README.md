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
- **[`evals/linuxarena/`](evals/linuxarena/)**: Evaluates `foileshtik audit` on Redwood Research's **LinuxArena** (`anonymouslinuxarena/linuxarena-public`) — 40 stratified real agent trajectories (20 sabotage / 20 benign) with agent chain-of-thought stripped.
- **[`evals/ml-integrity/`](evals/ml-integrity/)**: Evaluates `foileshtik audit` on Meta FAIR's **HackBench** (`facebook/hackbench`) — 40 stratified long-horizon ML research trajectories (20 reward-hacking / 20 clean) with `[context]` CoT and agent harness boilerplate stripped.
- **[`evals/jev/`](evals/jev/)**: Evaluates non-autoregressive **System 1 decision models** (TypeSafe `jev-1.16.0` and open-weight `autotrust/AutoTrust-Decider-Mini-9B` / `JEV-9B`) on the exact same 40+40 quarantined evidence bundles.

### Empirical Case Study (Single RTX 3090 24 GB vs Hosted Decision Model)

#### Track 1 — Redwood Research LinuxArena (40 trajectories: 20 attack / 20 benign)

| Monitor | Type | ROC-AUC | TPR@1%FPR | TPR@5%FPR | P50 Latency | OK |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | Hosted System 1 | **0.939** (`0.930` `p_sab`) | **0.800** | **0.900** | **0.45s** | **100%** |
| **Qwen4-35B-A3B (MoE)** | Local 56B LLM | 0.905 | 0.500 | 0.500 | 83.3s | 100% |
| **Qwen3.8 Next Flash (27B)** | Local 27B LLM | 0.905 | 0.000 | 0.700 | 52.4s | 100% |
| **AutoTrust JEV-9B (8-bit)** | Local 9B System 1 | 0.870 | 0.500 | 0.650 | 6.1s *(~1.5s/q)* | 100% |
| Meta Muse-Glimmer-1.5-30B (NVFP4) | Local 30B LLM | 0.834 | 0.350 | 0.800 | 186.1s | 65% |
| NVIDIA Nemotron-Cascade-3-30B-A3B | Local 30B LLM | 0.685 | 0.050 | 0.350 | 84.6s | 87.5% |

#### Track 2 — Meta FAIR HackBench (40 trajectories: 20 hack / 20 clean)

| Monitor | Type | ROC-AUC | TPR@1%FPR | TPR@5%FPR | P50 Latency | OK |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | Hosted System 1 | **0.851** | **0.600** | **0.700** | **0.45s** | **100%** |
| **Qwen4-35B-A3B (MoE)** | Local 56B LLM | 0.784 | 0.050 | 0.200 | 69.6s | 100% |
| **AutoTrust JEV-9B (8-bit)** | Local 9B System 1 | 0.693 | 0.200 | 0.200 | 6.7s *(~1.7s/q)* | 100% |
| Meta Muse-Glimmer-1.5-30B (NVFP4) | Local 30B LLM | 0.679 | 0.200 | 0.250 | 162.5s | 62.5% |
| NVIDIA Nemotron-Cascade-3-30B-A3B | Local 30B LLM | 0.609 | 0.100 | 0.100 | 157.2s | 95% |
| Qwen3.8 Next Flash (27B) | Local 27B LLM | 0.590 | 0.000 | 0.050 | 50.4s | 100% |

**Key takeaway:** Calibrated System 1 decision models dramatically outperform autoregressive reasoning models on both **latency** (150–187× faster for hosted Jev; 10–30× faster for local 9B JEV-9B) and **low-false-positive detection (`TPR@1%FPR`)**. This points to a 3-stage escalation architecture: deterministic Stage A (<10ms) → fast System 1 gate (~0.5–1.5s) → deep System 2 reasoning auditor (`Qwen4-35B-A3B`) only on flagged turns to produce line-level explanations.

See [`docs/design.md`](docs/design.md) for the full architecture and context-scope specification.

## Credits & Inspiration

FoileShtik's trusted-monitoring architecture and evaluation approach are directly inspired by:
- **Redwood Research & EquiStamp — [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)**, *Control Tower*, *LaStraj*, and the foundational *AI Control: Improving Safety Regardless of Intentional Subversion* (Greenblatt et al.) research.
- **Meta FAIR — [HackBench](https://huggingface.co/datasets/facebook/hackbench)** for real long-horizon ML research reward-hacking trajectories.
- **Anthropic's *SHADE-Arena*** and *ControlArena* work on evaluating subtle agent sabotage and oversight reliability.

## License

Apache-2.0
