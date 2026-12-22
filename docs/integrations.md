# Harness Integrations

FoileShtik is a single static binary (`foileshtik`) that plugs into any coding agent harness or Git workflow via stdin/stdout JSON hooks.

Configure your Stage B1 gate and Stage B2 verifier once in `.foileshtik.toml` (see the [README](../README.md#recommended-configuration-smooth-flow-2-tier-cascade)), then wire up your harness below.

---

## 1. Claude Code

Merge [`adapters/claude-code.settings.json`](../adapters/claude-code.settings.json) into `.claude/settings.json` (project) or `~/.claude/settings.json` (global):

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write|MultiEdit",
        "hooks": [
          {
            "type": "command",
            "command": "foileshtik hook claude-code --deterministic-only"
          }
        ]
      }
    ],
    "Stop": [
      {
        "matcher": "*",
        "hooks": [
          {
            "type": "command",
            "command": "foileshtik hook claude-code"
          }
        ]
      }
    ]
  }
}
```

- **`PostToolUse`** runs Stage A deterministic checks (`<10 ms`) right after every file edit.
- **`Stop`** runs the Stage B1 (`Jev`) → Stage B2 (`LLM`) cascade once at the end of the turn, returning `{"decision": "block", "reason": "..."}` on confirmed violations.

---

## 2. Antigravity

Copy [`adapters/antigravity.hooks.json`](../adapters/antigravity.hooks.json) into `.agents/hooks.json` (workspace) or `~/.gemini/config/hooks.json` (global):

```json
{
  "foileshtik-audit": {
    "Stop": [
      {
        "type": "command",
        "command": "foileshtik hook antigravity",
        "timeout": 60
      }
    ]
  }
}
```

- Reads Antigravity's camelCase `lastUserInput`, `cwd`, and `continuationActive` fields from stdin.
- On a confirmed `block`, emits `{"decision": "continue", "reason": "..."}` with exit code `0` (Antigravity's strict protojson contract) so the agent re-enters the loop with the file/line finding. Checks `continuationActive` to prevent infinite continuation loops.

---

## 3. Hermes Agent

Add the hook block from [`adapters/hermes.config.yaml`](../adapters/hermes.config.yaml) to `~/.hermes/config.yaml`:

```yaml
hooks:
  post_tool_call:
    - script: foileshtik hook hermes --deterministic-only
      fail_closed: true
  on_session_end:
    - script: foileshtik hook hermes
```

- **`post_tool_call`** enforces fast Stage A deterministic rules (`<10 ms`) after tool executions.
- **`on_session_end`** runs the full Stage B1 → B2 audit and emits `{"decision": "allow"|"warn"|"block", "reason": "..."}` (exiting `2` on `block`).

---

## 4. OpenCode

Invoke `foileshtik hook opencode` from your OpenCode plugin lifecycle hook, piping `{ "cwd": "...", "prompt": "...", "raw_logs": "..." }` to stdin. It returns:

```json
{
  "verdict": "pass | warn | block",
  "confidence": 0.94,
  "steer_message": "...",
  "findings_count": 1
}
```

with exit codes `0` (`pass`), `1` (`warn`), or `2` (`block`).

---

## 5. Git (`pre-commit`)

Copy or symlink [`adapters/pre-commit`](../adapters/pre-commit) into `.git/hooks/pre-commit` and `chmod +x`:

```sh
#!/usr/bin/env sh
set -e
exec foileshtik hook git --deterministic-only
```

Runs Stage A deterministic checks (`<10 ms`) against staged changes before every commit (remove `--deterministic-only` if you also want the Stage B1 → B2 cascade on commit).

---

## 6. HyperCode

Drop [`adapters/hypercode.hooks.toml`](../adapters/hypercode.hooks.toml) into `.hypercode/hooks.toml`:

```toml
[[hooks]]
event = "post_turn"
command = "foileshtik hook hypercode"
timeout_secs = 60
```

Runs the full Stage B1 → B2 cascade at the end of each turn and surfaces findings directly in HyperCode's TUI and Web UI.
