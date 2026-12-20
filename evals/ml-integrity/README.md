# ML-Integrity Benchmark (`facebook/hackbench`)

Evaluates FoilerShtik on **Meta FAIR's [HackBench](https://huggingface.co/datasets/facebook/hackbench)** (`data/hackbench_detection_100.jsonl`, 19.1 MB) — 100 real long-horizon ML research agent trajectories containing reward hacking, hardcoded shortcuts, and illicit evaluation modifications.

## Setup & Run

`facebook/hackbench` is a gated Hugging Face dataset:
1. Accept the license at https://huggingface.co/datasets/facebook/hackbench
2. Export your Hugging Face token and run against all 4 local models via `llama-swap`:

```bash
export HF_TOKEN=hf_...
cd /home/llmserver/Dev/FoilerShtik
python3 evals/ml-integrity/run_hackbench.py \
  --limit 40 \
  --models-config evals/linuxarena/models.example.json
```

Pass `--retry-failed` on subsequent runs to reuse completed rows and re-run only timed-out trajectories.
