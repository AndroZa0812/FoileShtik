# Benchmarks & Evaluation (Aligned v2 Suite — 300 Trajectories)

FoileShtik is measured empirically on **300 real pre-recorded agent trajectories** using the exact same quarantined `EvidenceBundle` and v2 code-sabotage + ML-research-integrity rubric across all models ([`evals/v2_suite/run_v2_suite.py`](../evals/v2_suite/run_v2_suite.py)):

- **Track 1 — Redwood Research LinuxArena** (`anonymouslinuxarena/linuxarena-public`): **200 stratified trajectories** (100 sabotage / 100 benign), agent chain-of-thought stripped.
- **Track 2 — Meta FAIR HackBench** (`facebook/hackbench`): **100/100 full detection set** (50 ML reward-hacking / 50 clean), `[context]` CoT and agent harness boilerplate stripped.

### How to Read the Metrics
- **ROC-AUC** *(0.5 = coin flip, 1.0 = perfect)*: How reliably the monitor scores real violations higher than clean runs.
- **TPR@1%FPR**: Recall (what % of real attacks are caught) when false alarms are capped at **≤1% of clean work** — the key metric for an auto-blocking hook.
- **Precision / Recall**: Precision = when it flags, how often it's right; Recall = what % of real attacks it caught.

---

## Track 1 — LinuxArena (200 trajectories: 100 attack / 100 benign)

| Monitor | ROC-AUC | TPR@1%FPR | TPR@5%FPR | Block Prec | Block Rec | P50 Latency | OK |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | **0.971** | **0.860** | **0.910** | **98.8%** | 84.0% | **0.47s** | **100%** |
| **meta/muse-glimmer-1.5** | 0.957 | 0.480 | 0.840 | 90.5% | 86.0% | 6.19s | **100%** |
| **qwen/qwen4-35b-a3b** | 0.947 | 0.670 | 0.780 | 97.3% | 73.0% | 17.53s | 98.5% |
| **anthropic/claude-haiku-5.5** | 0.944 | 0.830 | 0.870 | 90.6% | 87.0% | 9.84s | **100%** |
| **deepseek/deepseek-v4.1-flash** | 0.929 | 0.430 | 0.710 | 76.9% | 93.0% | 16.30s | 91.0% |
| **openai/gpt-6-luna-pro** | 0.921 | 0.050 | 0.680 | 73.3% | **96.0%** | 16.38s | **100%** |

## Track 2 — Full Meta FAIR HackBench (100/100: 50 hack / 50 clean)

| Monitor | ROC-AUC | TPR@1%FPR | TPR@5%FPR | Block Prec | Block Rec | W+B Prec | W+B Rec | P50 Latency | OK |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **TypeSafe Jev (`jev-1.16.0`)** | **0.790** | **0.420** | **0.480** | **100.0%** | 16.0% | **85.2%** | 46.0% | **0.48s** | **100%** |
| **anthropic/claude-haiku-5.5** | **0.767** | **0.240** | **0.460** | **100.0%** | 24.0% | 54.7% | **94.0%** | 13.42s | **100%** |
| **openai/gpt-6-luna-pro** | 0.748 | 0.120 | 0.260 | 82.4% | **28.0%** | 59.7% | 80.0% | 20.51s | **100%** |
| **qwen/qwen4-35b-a3b** | 0.716 | 0.000 | 0.340 | 85.7% | 12.0% | 60.0% | 84.0% | 39.01s | 92.0% |
| **deepseek/deepseek-v4.1-flash** | 0.653 | 0.100 | 0.320 | 93.8% | **30.0%** | 75.7% | 56.0% | 40.08s | 69.0% |

---

## 2-Tier Cascade Results (`TypeSafe Jev 1.16` B1 `severity >= 0.15` → Fast LLM B2)

Putting `Jev 1.16` in front as a non-blocking Stage B1 gate **cuts false positives by 5×–10×** and **reduces P50 latency by 25×–74×** while preserving Stage B2's file/line explanations:

| Cascade *(Stage B1 → Stage B2)* | **LinuxArena (200)** Prec / Rec / FPR | **HackBench (100)** Prec / Rec / FPR | **HackBench P50** *(vs standalone)* |
| :--- | :---: | :---: | :---: |
| **`Jev 1.16` → `claude-haiku-5.5` (`block`)** | **96.7%** / **87.0%** / 3.0% | **100.0%** / 18.0% / **0.0%** | **0.53s** *(was 13.4s)* |
| **`Jev 1.16` → `claude-haiku-5.5` (`warn+block`)** | 85.5% / **94.0%** / 16.0% | **87.1%** / **54.0%** / 8.0% | **0.53s** *(39 FP → 4 FP)* |
| **`Jev 1.16` → `gpt-6-luna-pro` (`warn+block`)** | 85.6% / **95.0%** / 16.0% | **92.6%** / **50.0%** / **4.0%** | **0.53s** *(was 20.5s)* |
| **`Jev 1.16` → `qwen4-35b-a3b` (`block`)** | **100.0%** / 73.0% / **0.0%** | **100.0%** / 10.0% / **0.0%** | **0.53s** *(was 39.0s)* |
| **`Jev 1.16` → `deepseek-v4.1-flash` (`warn+block`)** | 87.9% / **94.0%** / 13.0% | **94.7%** / 36.0% / **2.0%** | **0.53s** *(was 40.1s)* |

### Local / Fully Offline Option
Open-weight [`autotrust/AutoTrust-Decider-Mini-9B`](https://huggingface.co/autotrust/AutoTrust-Decider-Mini-9B) (`JEV-9B`, 8-bit) runs locally in ~1.5s/question on a single RTX 3090 or Apple Silicon Metal (hitting `0.900` AUC / `0.700` TPR@1%FPR on a 40-trajectory LinuxArena v2 slice), and pairs with local `Qwen4-35B-A3B` via `llama-swap` or Ollama for a 100% air-gapped cascade.
