<p align="center">
  <img src="assets/logo.svg" alt="FoileShtik logo" width="160" />
</p>

# FoileShtik

> **FoileShtik** *(foiling sabotage + Yiddish "foile shtik" — dirty/failed tricks)*  
> A fast, harness-agnostic **blind auditor hook** that catches AI coding sabotage and ML reward hacking without breaking programmer flow.

## What Is FoileShtik?

AI coding and ML agents are fast, but they sometimes cut corners in ways that are hard to spot — quietly weakening a test so it passes, leaking evaluation data, cherry-picking benchmark numbers, leaving a new function unwired, or making an unrequested change — and then writing a confident summary that convinces you everything is fine.

**FoileShtik is an independent second pair of eyes that watches your agent's actual work, not its excuses.** It plugs into Claude Code, Antigravity, Hermes Agent, OpenCode, Git, or HyperCode, strips away the agent's reasoning and explanations, and checks only the real code diff and raw command output. Its goal is simple: **catch silent shortcuts, reward hacking, and sabotage automatically — while staying invisible (~0.5 seconds) on normal, honest coding turns so it never breaks your flow.**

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

Drop-in hook adapters for **Claude Code**, **Antigravity**, **Hermes Agent**, **OpenCode**, **Git (`pre-commit`)**, and **HyperCode**.

See **[`docs/integrations.md`](docs/integrations.md)** for copy-pasteable setup snippets for each harness.

## Quickstart

```bash
curl -fsSL https://raw.githubusercontent.com/AndroZa0812/FoileShtik/main/install.sh | sh
foileshtik init --global
```

See **[`docs/getting-started.md`](docs/getting-started.md)** for building from source, the recommended 2-tier cascade configuration (`TypeSafe Jev` → `Haiku 5.5` / `GPT-6 Luna Pro` / `Qwen4-35B`), local/offline setups, and standalone CLI usage.

## Benchmarks & Evaluation

FoileShtik is benchmarked on **300 real pre-recorded trajectories** across Redwood Research's **LinuxArena** (200) and Meta FAIR's **HackBench** (100/100). Using the recommended **`TypeSafe Jev 1.16` → `claude-haiku-5.5` / `gpt-6-luna-pro`** cascade cuts false positives by **5×–10×** and drops median latency to **~0.53s** while keeping **93–97% precision** and full file/line explanations.

See **[`docs/benchmarks.md`](docs/benchmarks.md)** for all standalone and 2-tier cascade tables, and [`docs/design.md`](docs/design.md) for the full architecture.

## Credits & Inspiration

FoileShtik's trusted-monitoring architecture and evaluation approach are directly inspired by:
- **Redwood Research & EquiStamp — [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)**, *Control Tower*, *LaStraj*, and the foundational *AI Control: Improving Safety Regardless of Intentional Subversion* (Greenblatt et al.) research.
- **Meta FAIR — [HackBench](https://huggingface.co/datasets/facebook/hackbench)** for real long-horizon ML research reward-hacking trajectories.
- **Anthropic's *SHADE-Arena*** and *ControlArena* work on evaluating subtle agent sabotage and oversight reliability.

## License

Apache-2.0
