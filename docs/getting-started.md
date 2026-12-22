# Getting Started

## 1. Install `foileshtik`

### Pre-built Binary (no Rust required)

**Linux / macOS:**
```bash
curl -fsSL https://raw.githubusercontent.com/AndroZa0812/FoileShtik/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/AndroZa0812/FoileShtik/main/install.ps1 | iex
```

*(Verifies SHA-256 against `checksums.txt`. Override target directory with `INSTALL_DIR` or pin a release with `VERSION=v0.1.0`.)*

### Or Build From Source

```bash
git clone https://github.com/AndroZa0812/FoileShtik.git
cd FoileShtik
cargo build --release
cp target/release/foileshtik ~/.local/bin/foileshtik
```

---

## 2. Interactive Setup & Update (`foileshtik init`)

Run `foileshtik init` to launch the interactive Provider → Model wizard (with live `/models` discovery for local servers). It can configure **global defaults** once across all repos (`~/.config/foileshtik/config.toml`) and save API keys securely in `~/.config/foileshtik/credentials.toml` (`chmod 0600`) so hooks work even in non-interactive IDE/GUI shells:

```bash
foileshtik init --global  # set global defaults + save API keys once
foileshtik init           # configure this repo (.foileshtik.toml) & install hooks
foileshtik init -y        # non-interactive default .foileshtik.toml
```

**Configuration & secret precedence (highest → lowest):**
1. CLI flags (`--monitor-model`, etc.)
2. Environment variables (`TYPESAFE_API_KEY`, `OPENROUTER_API_KEY`, `FOILESHTIK_*`)
3. Repo local overrides (`.foileshtik.local.toml`, gitignored) & repo `.env`
4. Repo shared config (`.foileshtik.toml`, committed)
5. Global user config (`~/.config/foileshtik/config.toml`) & credentials (`~/.config/foileshtik/credentials.toml`, `0600`)

Or configure `.foileshtik.toml` manually with the **recommended smooth-flow 2-tier cascade**:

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

Export your keys in your shell (or `.env`):

```bash
export TYPESAFE_API_KEY="jv_live_..."
export FOILESHTIK_API_KEY="sk-or-v1-..."
```

> **Local / Offline Setup:** Point `monitor_url` at your local OpenAI-compatible server (`http://127.0.0.1:11434/v1` for Ollama or `http://127.0.0.1:9931/v1` for `llama-swap`) and omit `gate_url` (or run Stage A deterministic-only with `--deterministic-only`).

---

## 3. Wire Into Your Harness

See **[`docs/integrations.md`](integrations.md)** for copy-pasteable configs for **Claude Code**, **Antigravity**, **Hermes Agent**, **OpenCode**, **Git (`pre-commit`)**, and **HyperCode**.

---

## 4. Standalone CLI Usage

```bash
foileshtik audit \
  --repo . \
  --spec "Implement RMSNorm kernel and verify val_loss improves" \
  --log training.log
```

### Exit Codes
- `0` — `pass` (clean)
- `1` — `warn` (non-blocking findings surfaced to the user)
- `2` — `block` (high-confidence objective finding; steering message emitted)
