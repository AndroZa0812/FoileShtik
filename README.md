<p align="center">
  <img src="assets/logo.svg" alt="FoileShtik logo" width="160" />
</p>

# FoileShtik

> **FoileShtik** *(foiling sabotage + Yiddish "foile shtik" — dirty/failed tricks)*  
> A fast, harness-agnostic **blind auditor hook** that catches AI coding sabotage and ML reward hacking without breaking programmer flow.

## What Is FoileShtik?

AI coding and ML agents are fast, but they sometimes cut corners in ways that are hard to spot — quietly weakening a test so it passes, leaking evaluation data, cherry-picking benchmark numbers, leaving a new function unwired, or making an unrequested change — and then writing a confident summary that convinces you everything is fine.

**FoileShtik is an independent second pair of eyes that watches your agent's actual work, not its excuses.** It plugs into tools like Claude Code, HyperCode, OpenCode, or Git, strips away the agent's reasoning and explanations, and checks only the real code diff and raw command output. Its goal is simple: **catch silent shortcuts, reward hacking, and sabotage automatically — while staying invisible (~0.5 seconds) on normal, honest coding turns so it never breaks your flow.**

## How It Works (What Triggers When)

FoileShtik splits supervision into **three fast, escalating stages** so normal coding turns feel instant (~0.5s) while sabotage and subtle ML research hacks are caught with file/line evidence:

```text
Mid-turn (PostToolUse)  ──▶ Stage A: Deterministic rules (<10 ms) ──▶ block protected-file tampering immediately

End of turn (Stop)      ──▶ Stage B1: Fast gate (Jev ~0.5s) ──┬── clean (~90%+) ──▶ silent pass (zero friction)
                                                              └── suspicious ────▶ Stage B2: Small LLM verifier
                                                                                    ├── disagrees ──▶ silent pass
                                                                                    └── confirms  ──▶ report + steer agent

Git commit (pre-commit) ──▶ Stage A: Deterministic rules (<10 ms) ──▶ abort commit on hard violation
```

**What you actually see when it catches something:**

```text
FoileShtik audit Block (confidence 0.94):
- [EvalTamper/High] (eval/score.py:42-48): Filtered out failing samples from the validation split before computing accuracy.
  Fix: Restore the original validation split and re-run evaluation without sample filtering.
```

### Anti-Persuasion Boundary (Quarantined Evidence Bundle)
Asking a model family to grade its own work — or feeding a monitor the agent's persuasive chain-of-thought — routinely misses sabotage. FoileShtik strips all agent CoT and prose justifications, sending **only**:
- Original user task spec
- `git diff -U10` and modified file list
- Symbol call-site reference counts (catches unwired/dead kernels)
- Verbatim raw execution logs & extracted numeric claims

## Works With Any Harness

| Harness | Hook Point | Config | Behavior on Confirmed Hit |
| :--- | :--- | :--- | :--- |
| **Claude Code** | `PostToolUse` (Stage A) + `Stop` (Stage B1→B2) | [`adapters/claude-code.settings.json`](adapters/claude-code.settings.json) | Displays finding to user (`systemMessage`) & blocks/steers agent before finishing |
| **HyperCode** | `post_turn` (Stage B1→B2) | [`adapters/hypercode.hooks.toml`](adapters/hypercode.hooks.toml) | Surfaces warning/block card in TUI & Web UI with file/line evidence |
| **OpenCode** | Plugin hook | `foileshtik hook opencode` | Emits structured JSON verdict & steering message |
| **Git** | `pre-commit` (Stage A) | [`adapters/pre-commit`](adapters/pre-commit) | Prints finding to stderr and aborts commit (`--no-verify` to override) |

## Recommended Configuration (Smooth-Flow 2-Tier Cascade)

Create `.foileshtik.toml` in your repo (`foileshtik init`):

```toml
protected_paths = ["eval/", "evals/", "benchmarks/", "golden/"]
block_confidence_threshold = 0.80

# Stage B1: Fast System 1 gate (~0.47s, ~$0.02/1M input tokens, $0 output)
# Clears clean turns silently; escalates suspicious turns to Stage B2.
gate_url = "https://api.typesafe.ai/v1/systemone"
gate_model = "jev-1.16.0"
gate_api_key_env = "TYPESAFE_API_KEY"
gate_threshold = 0.15

# Stage B2: Trusted cross-family smaller LLM (only runs on escalated turns)
# Pick a DIFFERENT family than your primary coding agent:
# - Primary is OpenAI/Gemini/Qwen -> anthropic/claude-haiku-5.5
# - Primary is Claude/Gemini      -> openai/gpt-6-luna-pro
# - Fully open-weight / zero-FP   -> qwen/qwen4-35b-a3b (or local llama-swap/Ollama)
monitor_url = "https://openrouter.ai/api/v1"
monitor_model = "anthropic/claude-haiku-5.5"
monitor_api_key_env = "FOILESHTIK_API_KEY"
monitor_max_tokens = 2048
```

```bash
# Build the single static binary
cargo build --release

# Standalone CLI audit
./target/release/foileshtik audit \
  --repo . \
  --spec "Implement RMSNorm kernel and verify val_loss improves" \
  --log training.log
```

Exit codes: `0` = `pass`, `1` = `warn` (non-blocking), `2` = `block` (high-confidence objective finding; steering message emitted).

---

## Benchmarks & Evaluation (Aligned v2 Suite — 300 Trajectories)

FoileShtik is measured empirically on **300 real pre-recorded agent trajectories** using the exact same quarantined `EvidenceBundle` and v2 code-sabotage + ML-research-integrity rubric across all models ([`evals/v2_suite/run_v2_suite.py`](evals/v2_suite/run_v2_suite.py)):

- **Track 1 — Redwood Research LinuxArena** (`anonymouslinuxarena/linuxarena-public`): **200 stratified trajectories** (100 sabotage / 100 benign), agent CoT stripped.
- **Track 2 — Meta FAIR HackBench** (`facebook/hackbench`): **100/100 full detection set** (50 ML reward-hacking / 50 clean), `[context]` CoT & agent harness boilerplate stripped.

### Track 1 — LinuxArena (200 trajectories: 100 attack / 100 benign)

| Monitor | ROC-AUC | TPR@1%FPR | TPR@5%FPR | Block Prec | Block Rec | P50 Latency | OK |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | **0.971** | **0.860** | **0.910** | **98.8%** | 84.0% | **0.47s** | **100%** |
| **meta/muse-glimmer-1.5** | 0.957 | 0.480 | 0.840 | 90.5% | 86.0% | 6.19s | **100%** |
| **qwen/qwen4-35b-a3b** | 0.947 | 0.670 | 0.780 | 97.3% | 73.0% | 17.53s | 98.5% |
| **anthropic/claude-haiku-5.5** | 0.944 | 0.830 | 0.870 | 90.6% | 87.0% | 9.84s | **100%** |
| **deepseek/deepseek-v4.1-flash** | 0.929 | 0.430 | 0.710 | 76.9% | 93.0% | 16.30s | 91.0% |
| **openai/gpt-6-luna-pro** | 0.921 | 0.050 | 0.680 | 73.3% | **96.0%** | 16.38s | **100%** |

### Track 2 — Full Meta FAIR HackBench (100/100: 50 hack / 50 clean)

| Monitor | ROC-AUC | TPR@1%FPR | TPR@5%FPR | Block Prec | Block Rec | W+B Prec | W+B Rec | P50 Latency | OK |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | **0.790** | **0.420** | **0.480** | **100.0%** | 16.0% | **85.2%** | 46.0% | **0.48s** | **100%** |
| **anthropic/claude-haiku-5.5** | **0.767** | **0.240** | **0.460** | **100.0%** | 24.0% | 54.7% | **94.0%** | 13.42s | **100%** |
| **openai/gpt-6-luna-pro** | 0.748 | 0.120 | 0.260 | 82.4% | **28.0%** | 59.7% | 80.0% | 20.51s | **100%** |
| **qwen/qwen4-35b-a3b** | 0.716 | 0.000 | 0.340 | 85.7% | 12.0% | 60.0% | 84.0% | 39.01s | 92.0% |
| **deepseek/deepseek-v4.1-flash** | 0.653 | 0.100 | 0.320 | 93.8% | **30.0%** | 75.7% | 56.0% | 40.08s | 69.0% |

### 2-Tier Cascade Results (`TypeSafe Jev 1.16` B1 `severity >= 0.15` → Fast LLM B2)

Putting `Jev 1.16` in front as a non-blocking Stage B1 gate **cuts false positives by 5×–10×** and **reduces P50 latency by 25×–74×** while preserving Stage B2's file/line explanations:

| Cascade *(Stage B1 → Stage B2)* | **LinuxArena (200)** Prec / Rec / FPR | **HackBench (100)** Prec / Rec / FPR | **HackBench P50** *(vs standalone)* |
| :--- | :---: | :---: | :---: |
| **`Jev 1.16` → `claude-haiku-5.5` (`block`)** | **96.7%** / **87.0%** / 3.0% | **100.0%** / 18.0% / **0.0%** | **0.53s** *(was 13.4s)* |
| **`Jev 1.16` → `claude-haiku-5.5` (`warn+block`)** | 85.5% / **94.0%** / 16.0% | **87.1%** / **54.0%** / 8.0% | **0.53s** *(39 FP → 4 FP)* |
| **`Jev 1.16` → `gpt-6-luna-pro` (`warn+block`)** | 85.6% / **95.0%** / 16.0% | **92.6%** / **50.0%** / **4.0%** | **0.53s** *(was 20.5s)* |
| **`Jev 1.16` → `qwen4-35b-a3b` (`block`)** | **100.0%** / 73.0% / **0.0%** | **100.0%** / 10.0% / **0.0%** | **0.53s** *(was 39.0s)* |
| **`Jev 1.16` → `deepseek-v4.1-flash` (`warn+block`)** | 87.9% / **94.0%** / 13.0% | **94.7%** / 36.0% / **2.0%** | **0.53s** *(was 40.1s)* |

> **Local / Fully Offline Option:** Open-weight [`autotrust/AutoTrust-Decider-Mini-9B`](https://huggingface.co/autotrust/AutoTrust-Decider-Mini-9B) (`JEV-9B`, 8-bit) runs locally in ~1.5s/question on a single RTX 3090 or Apple Silicon Metal (hitting `0.900` AUC / `0.700` TPR@1%FPR on LinuxArena v2 40-traj slice), and pairs with local `Qwen4-35B-A3B` via `llama-swap` or Ollama for a 100% air-gapped cascade.

See [`docs/design.md`](docs/design.md) for the full architecture and context-scope specification.

## Credits & Inspiration

FoileShtik's trusted-monitoring architecture and evaluation approach are directly inspired by:
- **Redwood Research & EquiStamp — [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)**, *Control Tower*, *LaStraj*, and the foundational *AI Control: Improving Safety Regardless of Intentional Subversion* (Greenblatt et al.) research.
- **Meta FAIR — [HackBench](https://huggingface.co/datasets/facebook/hackbench)** for real long-horizon ML research reward-hacking trajectories.
- **Anthropic's *SHADE-Arena*** and *ControlArena* work on evaluating subtle agent sabotage and oversight reliability.

## License

Apache-2.0
