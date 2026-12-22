use crate::config::{AuditConfig, CONFIG_FILENAME};
use std::io::{self, BufRead, Write};
use std::path::Path;

const TYPESAFE_GATE_URL: &str = "https://api.typesafe.ai/v1/systemone";
const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1";

/// Run the interactive (or non-interactive) initialization / update wizard.
pub fn run_init(repo: &Path, non_interactive: bool) -> io::Result<()> {
    let config_path = repo.join(CONFIG_FILENAME);
    let existing = config_path.exists();

    if non_interactive {
        if existing {
            println!("{} already exists (unchanged).", config_path.display());
            return Ok(());
        }
        std::fs::write(&config_path, AuditConfig::render_default_toml())?;
        println!("Created {}", config_path.display());
        return Ok(());
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    run_init_with_io(repo, &mut reader, &mut writer)
}

pub fn run_init_with_io<R: BufRead, W: Write>(
    repo: &Path,
    reader: &mut R,
    out: &mut W,
) -> io::Result<()> {
    let config_path = repo.join(CONFIG_FILENAME);
    let mut cfg = if config_path.exists() {
        writeln!(
            out,
            "Found existing {} — press Enter to keep current values.\n",
            config_path.display()
        )?;
        AuditConfig::load_for_repo(repo)
    } else {
        writeln!(out, "FoileShtik setup wizard ({})\n", config_path.display())?;
        AuditConfig::default()
    };

    // 1. Protected paths
    let cur_paths = cfg.protected_paths.join(", ");
    let paths_ans = prompt_line(
        reader,
        out,
        &format!("Protected paths (comma-separated) [{cur_paths}]: "),
    )?;
    if !paths_ans.is_empty() {
        cfg.protected_paths = paths_ans
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }

    // 2. Stage B1 fast gate (TypeSafe Jev)
    let gate_default = cfg.gate_url.is_some() || !config_path.exists();
    let use_gate = prompt_yes_no(
        reader,
        out,
        "Enable Stage B1 fast gate (TypeSafe Jev ~0.5s, clears clean turns silently)?",
        gate_default,
    )?;
    if use_gate {
        let cur_url = cfg.gate_url.as_deref().unwrap_or(TYPESAFE_GATE_URL);
        let url_ans = prompt_line(reader, out, &format!("  Gate URL [{cur_url}]: "))?;
        cfg.gate_url = Some(if url_ans.is_empty() {
            cur_url.to_string()
        } else {
            url_ans
        });

        let cur_model = cfg.gate_model.as_deref().unwrap_or("jev-1.16.0");
        let model_ans = prompt_line(reader, out, &format!("  Gate model [{cur_model}]: "))?;
        cfg.gate_model = Some(if model_ans.is_empty() {
            cur_model.to_string()
        } else {
            model_ans
        });

        let cur_thresh = format!("{:.2}", cfg.gate_threshold);
        let thresh_ans = prompt_line(
            reader,
            out,
            &format!("  Escalation threshold (0.0-1.0) [{cur_thresh}]: "),
        )?;
        if let Ok(v) = thresh_ans.parse::<f32>() {
            cfg.gate_threshold = v.clamp(0.0, 1.0);
        }

        let cur_env = cfg
            .gate_api_key_env
            .as_deref()
            .unwrap_or("TYPESAFE_API_KEY");
        let env_ans = prompt_line(
            reader,
            out,
            &format!("  Gate API key env var [{cur_env}]: "),
        )?;
        cfg.gate_api_key_env = Some(if env_ans.is_empty() {
            cur_env.to_string()
        } else {
            env_ans
        });
    } else {
        cfg.gate_url = None;
        cfg.gate_model = None;
    }

    // 3. Stage B2 trusted smaller LLM verifier
    writeln!(
        out,
        "\nStage B2 trusted verifier (runs only on escalated turns):"
    )?;
    writeln!(
        out,
        "  1) OpenRouter: anthropic/claude-haiku-5.5   (best if primary is OpenAI/Gemini/Qwen)"
    )?;
    writeln!(
        out,
        "  2) OpenRouter: openai/gpt-6-luna-pro        (best if primary is Claude/Gemini)"
    )?;
    writeln!(
        out,
        "  3) OpenRouter: qwen/qwen4-35b-a3b           (open-weight, 0-FP cascade)"
    )?;
    writeln!(
        out,
        "  4) Local server (Ollama / llama-swap / custom OpenAI-compatible URL)"
    )?;
    writeln!(out, "  5) None (Stage A deterministic checks only)")?;
    let default_choice = if cfg.monitor_model.is_some() {
        "keep"
    } else {
        "1"
    };
    let choice = prompt_line(
        reader,
        out,
        &format!("Select Stage B2 verifier [{default_choice}]: "),
    )?;
    match choice.as_str() {
        "" if default_choice == "keep" => {}
        "" | "1" => {
            cfg.monitor_url = Some(OPENROUTER_URL.to_string());
            cfg.monitor_model = Some("anthropic/claude-haiku-5.5".to_string());
            cfg.monitor_api_key_env = Some("FOILESHTIK_API_KEY".to_string());
        }
        "2" => {
            cfg.monitor_url = Some(OPENROUTER_URL.to_string());
            cfg.monitor_model = Some("openai/gpt-6-luna-pro".to_string());
            cfg.monitor_api_key_env = Some("FOILESHTIK_API_KEY".to_string());
        }
        "3" => {
            cfg.monitor_url = Some(OPENROUTER_URL.to_string());
            cfg.monitor_model = Some("qwen/qwen4-35b-a3b".to_string());
            cfg.monitor_api_key_env = Some("FOILESHTIK_API_KEY".to_string());
        }
        "4" => {
            let cur_url = cfg
                .monitor_url
                .as_deref()
                .unwrap_or("http://127.0.0.1:11434/v1");
            let u = prompt_line(reader, out, &format!("  Monitor base URL [{cur_url}]: "))?;
            cfg.monitor_url = Some(if u.is_empty() { cur_url.to_string() } else { u });
            let cur_m = cfg.monitor_model.as_deref().unwrap_or("qwen4-35b-a3b");
            let m = prompt_line(reader, out, &format!("  Monitor model ID [{cur_m}]: "))?;
            cfg.monitor_model = Some(if m.is_empty() { cur_m.to_string() } else { m });
        }
        "5" => {
            cfg.monitor_url = None;
            cfg.monitor_model = None;
        }
        _ => {}
    }

    // Write .foileshtik.toml
    let toml_out = toml::to_string_pretty(&cfg).map_err(io::Error::other)?;
    std::fs::write(&config_path, toml_out)?;
    writeln!(out, "\nSaved {}", config_path.display())?;

    // 4. Optional harness hook installation
    writeln!(
        out,
        "\nInstall harness hook config in this repo? (comma-separated, or Enter to skip)"
    )?;
    writeln!(out, "  1) Claude Code  (.claude/settings.json)")?;
    writeln!(out, "  2) Antigravity  (.agents/hooks.json)")?;
    writeln!(out, "  3) Git          (.git/hooks/pre-commit)")?;
    writeln!(out, "  4) HyperCode    (.hypercode/hooks.toml)")?;
    let hooks_ans = prompt_line(reader, out, "Install hooks [skip]: ")?;
    for token in hooks_ans
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match token {
            "1" => {
                install_claude_code_hook(repo)?;
                writeln!(
                    out,
                    "  Updated {}",
                    repo.join(".claude/settings.json").display()
                )?;
            }
            "2" => {
                install_antigravity_hook(repo)?;
                writeln!(
                    out,
                    "  Updated {}",
                    repo.join(".agents/hooks.json").display()
                )?;
            }
            "3" => {
                install_git_hook(repo)?;
                writeln!(
                    out,
                    "  Installed {}",
                    repo.join(".git/hooks/pre-commit").display()
                )?;
            }
            "4" => {
                install_hypercode_hook(repo)?;
                writeln!(
                    out,
                    "  Updated {}",
                    repo.join(".hypercode/hooks.toml").display()
                )?;
            }
            _ => {}
        }
    }

    // 5. Env var reminder
    writeln!(out, "\nDone! Remember to export any configured API keys:")?;
    if cfg.gate_url.is_some()
        && let Some(env_name) = &cfg.gate_api_key_env
    {
        writeln!(out, "  export {env_name}=\"...\"")?;
    }
    if cfg.monitor_url.as_deref() == Some(OPENROUTER_URL)
        && let Some(env_name) = &cfg.monitor_api_key_env
    {
        writeln!(out, "  export {env_name}=\"...\"")?;
    }
    Ok(())
}

fn prompt_line<R: BufRead, W: Write>(
    reader: &mut R,
    out: &mut W,
    prompt: &str,
) -> io::Result<String> {
    write!(out, "{prompt}")?;
    out.flush()?;
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(line.trim().to_string())
}

fn prompt_yes_no<R: BufRead, W: Write>(
    reader: &mut R,
    out: &mut W,
    question: &str,
    default_yes: bool,
) -> io::Result<bool> {
    let hint = if default_yes { "Y/n" } else { "y/N" };
    let ans = prompt_line(reader, out, &format!("{question} [{hint}]: "))?;
    match ans.to_ascii_lowercase().as_str() {
        "" => Ok(default_yes),
        "y" | "yes" => Ok(true),
        "n" | "no" => Ok(false),
        _ => Ok(default_yes),
    }
}

/// Merge FoileShtik hooks into `.claude/settings.json` without clobbering existing keys.
pub fn install_claude_code_hook(repo: &Path) -> io::Result<()> {
    let path = repo.join(".claude/settings.json");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut root: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    let hooks = root
        .as_object_mut()
        .ok_or_else(|| io::Error::other("settings.json root is not an object"))?
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));

    if let Some(obj) = hooks.as_object_mut() {
        obj.insert(
            "PostToolUse".into(),
            serde_json::json!([{
                "matcher": "Edit|Write|MultiEdit",
                "hooks": [{ "type": "command", "command": "foileshtik hook claude-code --deterministic-only" }]
            }]),
        );
        obj.insert(
            "Stop".into(),
            serde_json::json!([{
                "matcher": "*",
                "hooks": [{ "type": "command", "command": "foileshtik hook claude-code" }]
            }]),
        );
    }

    let formatted = serde_json::to_string_pretty(&root).map_err(io::Error::other)?;
    std::fs::write(&path, format!("{formatted}\n"))
}

/// Merge FoileShtik into `.agents/hooks.json` without clobbering other hooks.
pub fn install_antigravity_hook(repo: &Path) -> io::Result<()> {
    let path = repo.join(".agents/hooks.json");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut root: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    if let Some(obj) = root.as_object_mut() {
        obj.insert(
            "foileshtik-audit".into(),
            serde_json::json!({
                "Stop": [{
                    "type": "command",
                    "command": "foileshtik hook antigravity",
                    "timeout": 60
                }]
            }),
        );
    }

    let formatted = serde_json::to_string_pretty(&root).map_err(io::Error::other)?;
    std::fs::write(&path, format!("{formatted}\n"))
}

fn install_git_hook(repo: &Path) -> io::Result<()> {
    let path = repo.join(".git/hooks/pre-commit");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let script = "#!/usr/bin/env sh\nset -e\nexec foileshtik hook git --deterministic-only\n";
    std::fs::write(&path, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms)?;
    }
    Ok(())
}

fn install_hypercode_hook(repo: &Path) -> io::Result<()> {
    let path = repo.join(".hypercode/hooks.toml");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let block = "\n[[hooks]]\nevent = \"post_turn\"\ncommand = \"foileshtik hook hypercode\"\ntimeout_secs = 60\n";
    let mut existing = std::fs::read_to_string(&path).unwrap_or_default();
    if !existing.contains("foileshtik hook hypercode") {
        existing.push_str(block);
        std::fs::write(&path, existing)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn interactive_init_writes_and_updates_config_and_merges_hooks() {
        let dir = std::env::temp_dir().join(format!("foileshtik-init-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), r#"{"theme": "dark"}"#).unwrap();

        // Fresh init: keep protected paths, enable gate (defaults), pick option 2 (gpt-6-luna-pro), install Claude Code + Antigravity hooks.
        let input = "\nY\n\n\n\n\n2\n1,2\n";
        let mut reader = Cursor::new(input.as_bytes());
        let mut out = Vec::new();
        run_init_with_io(&dir, &mut reader, &mut out).unwrap();

        let cfg = AuditConfig::load_for_repo(&dir);
        assert_eq!(cfg.gate_model.as_deref(), Some("jev-1.16.0"));
        assert_eq!(cfg.monitor_model.as_deref(), Some("openai/gpt-6-luna-pro"));

        // Verify .claude/settings.json preserved existing "theme" key.
        let claude: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(".claude/settings.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(claude["theme"], "dark");
        assert!(claude["hooks"]["Stop"].is_array());
        assert!(dir.join(".agents/hooks.json").exists());

        // Re-running init with all Enters preserves existing values.
        let keep_input = "\n\n\n\n\n\n\n\n";
        let mut reader2 = Cursor::new(keep_input.as_bytes());
        let mut out2 = Vec::new();
        run_init_with_io(&dir, &mut reader2, &mut out2).unwrap();
        let cfg2 = AuditConfig::load_for_repo(&dir);
        assert_eq!(cfg2.monitor_model.as_deref(), Some("openai/gpt-6-luna-pro"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
