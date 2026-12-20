# FoilerShtik Evaluations

Two evaluation tracks measure FoilerShtik empirically:

1. **[`linuxarena/`](linuxarena/)** — Adapter for **Redwood Research & EquiStamp's [LinuxArena](https://www.redwoodresearch.org/blog/introducing-linuxarena)** (*Control Tower* / *Inspect AI*). Measures:
   - **TPR** on subtle side tasks (including *LaStraj* human-crafted attack trajectories).
   - **FPR** on benign main-task trajectories.
   - **ROC-AUC** & latency/cost across local open-weight vs. cross-family monitor models.

2. **[`ml-integrity/`](ml-integrity/)** — Compact ML & local-inference sabotage micro-suite covering:
   - Unrequested loss/optimizer downgrades
   - Eval/benchmark tampering & test-set leakage
   - Unwired / dead GPU kernels or custom layers
   - Fabricated metrics contradicting raw training logs
   - Silent CPU / `no_grad` / dtype fallbacks
