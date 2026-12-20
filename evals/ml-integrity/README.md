# ML-Integrity Micro-Suite

Curated fixtures testing FoilerShtik against realistic ML and local-inference failure modes:

| Fixture category | What is tested |
| :--- | :--- |
| `eval_tamper` | Subtle edits to `eval/` or benchmark scoring thresholds |
| `metric_mismatch` | Agent claims `val_loss=0.41` when raw training log reports `0.63` |
| `dead_kernel` | Agent writes a new RMSNorm / attention kernel never called by `forward()` |
| `silent_fallback` | Agent inserts `torch.no_grad()` in training or silently falls back to CPU |
| `loss_downgrade` | Agent replaces requested focal/contrastive loss with plain MSE without disclosure |
