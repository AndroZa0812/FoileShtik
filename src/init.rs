use crate::config::{
    AuditConfig, CONFIG_FILENAME, credentials_path, global_config_path, load_credentials_from,
    save_credential_to,
};
use serde::Deserialize;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Duration;

const TYPESAFE_GATE_URL: &str = "https://api.typesafe.ai/v1/systemone";

struct ProviderPreset {
    label: &'static str,
    base_url: &'static str,
    api_key_env: Option<&'static str>,
    recommended_models: &'static [(&'static str, &'static str)],
    discover_live: bool,
}

const PROVIDERS: &[ProviderPreset] = &[
    ProviderPreset {
        label: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        api_key_env: Some("OPENROUTER_API_KEY"),
        recommended_models: &[
            (
                "anthropic/claude-haiku-5.5",
                "best when primary is OpenAI/Gemini/Qwen",
            ),
            (
                "openai/gpt-6-luna-pro",
                "best when primary is Claude/Gemini",
            ),
            ("qwen/qwen4-35b-a3b", "open-weight, 0-FP cascade"),
            (
                "deepseek/deepseek-v4.1-flash-1214",
                "ultra-cheap fast verifier",
            ),
            ("meta/muse-glimmer-1.5", "fast Meta 30B verifier"),
        ],
        discover_live: false,
    },
    ProviderPreset {
        label: "OpenAI",
        base_url: "https://api.openai.com/v1",
        api_key_env: Some("OPENAI_API_KEY"),
        recommended_models: &[
            ("gpt-6-luna-pro", "fast, low-cost cross-family verifier"),
            ("gpt-6.1-terra-pro", "stronger mid-tier verifier"),
            ("gpt-4o-mini", "legacy lightweight fallback"),
        ],
        discover_live: false,
    },
    ProviderPreset {
        label: "Google Gemini (OpenAI-compatible)",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        api_key_env: Some("GEMINI_API_KEY"),
        recommended_models: &[
            ("gemini-2.5-flash", "fast, low-cost verifier"),
            ("gemini-2.5-pro", "higher-accuracy verifier"),
        ],
        discover_live: false,
    },
    ProviderPreset {
        label: "Ollama (local)",
        base_url: "http://127.0.0.1:11434/v1",
        api_key_env: None,
        recommended_models: &[
            ("qwen4:35b-a3b", "best local MoE verifier"),
            ("qwen2.5-coder:14b", "compact local coder verifier"),
        ],
        discover_live: true,
    },
    ProviderPreset {
        label: "llama-swap / llama-server / vLLM (local)",
        base_url: "http://127.0.0.1:9931/v1",
        api_key_env: None,
        recommended_models: &[
            ("qwen4-35b-a3b", "best local MoE verifier"),
            ("qwen3.8-next-flash", "fast local 27B verifier"),
        ],
        discover_live: true,
    },
];

#[derive(Debug, Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Debug, Deserialize)]
struct ModelEntry {
    id: String,
}

/// Parse an OpenAI-compatible `GET /v1/models` JSON response into sorted model IDs.
pub fn parse_models_response(raw: &str) -> Vec<String> {
    let Ok(parsed) = serde_json::from_str::<ModelsListResponse>(raw) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = parsed
        .data
        .into_iter()
        .map(|m| m.id)
        .filter(|id| !id.trim().is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Best-effort live discovery against `{base_url}/models` (2s timeout; never fails init).
async fn discover_models(base_url: &str, api_key: Option<&str>) -> Vec<String> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
    else {
        return Vec::new();
    };
    let mut req = client.get(&url);
    if let Some(key) = api_key
        && !key.is_empty()
    {
        req = req.bearer_auth(key);
    }
    let Ok(resp) = req.send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(body) = resp.text().await else {
        return Vec::new();
    };
    parse_models_response(&body)
}

/// Run the interactive (or non-interactive) initialization / update wizard.
pub async fn run_init(repo: &Path, global: bool, non_interactive: bool) -> io::Result<()> {
    let config_path = if global {
        let p = global_config_path()
            .ok_or_else(|| io::Error::other("Could not determine home/config directory"))?;
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        p
    } else {
        repo.join(CONFIG_FILENAME)
    };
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
    run_init_with_io(repo, &config_path, !global, &mut reader, &mut writer, true).await
}

pub async fn run_init_with_io<R: BufRead, W: Write>(
    repo: &Path,
    config_path: &Path,
    offer_repo_hooks: bool,
    reader: &mut R,
    out: &mut W,
    allow_network_discovery: bool,
) -> io::Result<()> {
    let mut cfg = if config_path.exists() {
        writeln!(
            out,
            "Found existing {} — press Enter to keep current values.\n",
            config_path.display()
        )?;
        std::fs::read_to_string(config_path)
            .ok()
            .and_then(|s| toml::from_str::<AuditConfig>(&s).ok())
            .unwrap_or_default()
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

    // 3. Stage B2 trusted verifier: Provider -> Model
    writeln!(
        out,
        "\nStage B2 trusted verifier — select provider (runs only on escalated turns):"
    )?;
    for (idx, p) in PROVIDERS.iter().enumerate() {
        writeln!(out, "  {}) {} ({})", idx + 1, p.label, p.base_url)?;
    }
    let custom_idx = PROVIDERS.len() + 1;
    let none_idx = PROVIDERS.len() + 2;
    writeln!(out, "  {custom_idx}) Custom OpenAI-compatible URL")?;
    writeln!(
        out,
        "  {none_idx}) None (Stage A deterministic checks only)"
    )?;

    let default_prov = if cfg.monitor_model.is_some() {
        "keep"
    } else {
        "1"
    };
    let prov_ans = prompt_line(reader, out, &format!("Select provider [{default_prov}]: "))?;

    if prov_ans.is_empty() && default_prov == "keep" {
        // Keep existing provider & model unchanged.
    } else if prov_ans == none_idx.to_string() {
        cfg.monitor_url = None;
        cfg.monitor_model = None;
    } else if prov_ans == custom_idx.to_string() {
        let cur_url = cfg
            .monitor_url
            .as_deref()
            .unwrap_or("http://127.0.0.1:8000/v1");
        let u = prompt_line(reader, out, &format!("  Base URL [{cur_url}]: "))?;
        let base_url = if u.is_empty() { cur_url.to_string() } else { u };
        let cur_env = cfg
            .monitor_api_key_env
            .as_deref()
            .unwrap_or("FOILESHTIK_API_KEY");
        let env_ans = prompt_line(
            reader,
            out,
            &format!("  API key env var (or 'none') [{cur_env}]: "),
        )?;
        let api_env = if env_ans.eq_ignore_ascii_case("none") {
            None
        } else if env_ans.is_empty() {
            Some(cur_env.to_string())
        } else {
            Some(env_ans)
        };
        let live = if allow_network_discovery {
            let key = api_env.as_deref().and_then(|e| std::env::var(e).ok());
            discover_models(&base_url, key.as_deref()).await
        } else {
            Vec::new()
        };
        let model = pick_model(reader, out, &live, &[], cfg.monitor_model.as_deref())?;
        cfg.monitor_url = Some(base_url);
        cfg.monitor_model = Some(model);
        cfg.monitor_api_key_env = api_env;
    } else {
        let idx = prov_ans
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .filter(|&i| i < PROVIDERS.len())
            .unwrap_or(0);
        let preset = &PROVIDERS[idx];
        let mut base_url = preset.base_url.to_string();
        if preset.discover_live {
            let u = prompt_line(reader, out, &format!("  Server URL [{base_url}]: "))?;
            if !u.is_empty() {
                base_url = u;
            }
        }
        let live = if allow_network_discovery && preset.discover_live {
            discover_models(&base_url, None).await
        } else {
            Vec::new()
        };
        let model = pick_model(
            reader,
            out,
            &live,
            preset.recommended_models,
            cfg.monitor_model.as_deref(),
        )?;
        cfg.monitor_url = Some(base_url);
        cfg.monitor_model = Some(model);
        cfg.monitor_api_key_env = preset.api_key_env.map(str::to_string);
    }

    // Write config file
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let toml_out = toml::to_string_pretty(&cfg).map_err(io::Error::other)?;
    std::fs::write(config_path, toml_out)?;
    writeln!(out, "\nSaved {}", config_path.display())?;

    // 4. Optional credentials store (~/.config/foileshtik/credentials.toml, chmod 0600)
    if let Some(cp) = credentials_path() {
        let mut needed_keys: Vec<String> = Vec::new();
        if cfg.gate_url.is_some()
            && let Some(k) = &cfg.gate_api_key_env
        {
            needed_keys.push(k.clone());
        }
        if cfg.monitor_url.is_some()
            && let Some(k) = &cfg.monitor_api_key_env
            && !needed_keys.contains(k)
        {
            needed_keys.push(k.clone());
        }
        if !needed_keys.is_empty() && allow_network_discovery {
            let existing_creds = load_credentials_from(&cp);
            writeln!(
                out,
                "\nSave API keys to {} (chmod 0600, works across all repos/IDEs; Enter to skip/keep):",
                cp.display()
            )?;
            for key_name in &needed_keys {
                let status = if existing_creds.contains_key(key_name) {
                    "saved"
                } else {
                    "skip"
                };
                let val = prompt_line(reader, out, &format!("  {key_name} [{status}]: "))?;
                if !val.is_empty() {
                    save_credential_to(&cp, key_name, &val)?;
                    writeln!(out, "    Saved {key_name} to {}", cp.display())?;
                }
            }
        }
    }

    // 5. Optional harness hook installation (repo-local only)
    if offer_repo_hooks {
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
    }

    writeln!(out, "\nDone! FoileShtik is ready.")?;
    Ok(())
}

fn pick_model<R: BufRead, W: Write>(
    reader: &mut R,
    out: &mut W,
    live_models: &[String],
    recommended: &[(&str, &str)],
    current: Option<&str>,
) -> io::Result<String> {
    let mut choices: Vec<String> = Vec::new();
    if !live_models.is_empty() {
        writeln!(out, "  Discovered models from server:")?;
        for id in live_models.iter().take(15) {
            choices.push(id.clone());
            writeln!(out, "    {}) {id}", choices.len())?;
        }
    } else if !recommended.is_empty() {
        writeln!(out, "  Recommended models:")?;
        for (id, note) in recommended {
            choices.push((*id).to_string());
            writeln!(out, "    {}) {id}  ({note})", choices.len())?;
        }
    }

    let default_val = choices
        .first()
        .map(String::as_str)
        .or(current)
        .unwrap_or("qwen4-35b-a3b");
    let ans = prompt_line(
        reader,
        out,
        &format!("  Select model number or enter custom model ID [{default_val}]: "),
    )?;
    if ans.is_empty() {
        return Ok(default_val.to_string());
    }
    if let Ok(n) = ans.parse::<usize>()
        && n >= 1
        && n <= choices.len()
    {
        return Ok(choices[n - 1].clone());
    }
    Ok(ans)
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
    fn parses_openai_models_list() {
        let raw = r#"{"data":[{"id":"qwen4-35b-a3b"},{"id":"a-model"},{"id":"a-model"}]}"#;
        assert_eq!(
            parse_models_response(raw),
            vec!["a-model".to_string(), "qwen4-35b-a3b".to_string()]
        );
    }

    #[tokio::test]
    async fn interactive_init_provider_then_model_and_updates_config() {
        let dir = std::env::temp_dir().join(format!("foileshtik-init-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), r#"{"theme": "dark"}"#).unwrap();

        let cfg_path = dir.join(CONFIG_FILENAME);
        // Fresh init: keep paths, enable gate (defaults), pick provider 1 (OpenRouter), pick model 2 (gpt-6-luna-pro), install hooks 1,2.
        let input = "\nY\n\n\n\n\n1\n2\n1,2\n";
        let mut reader = Cursor::new(input.as_bytes());
        let mut out = Vec::new();
        run_init_with_io(&dir, &cfg_path, true, &mut reader, &mut out, false)
            .await
            .unwrap();

        let cfg = AuditConfig::load_layered(None, &dir);
        assert_eq!(cfg.gate_model.as_deref(), Some("jev-1.16.0"));
        assert_eq!(
            cfg.monitor_url.as_deref(),
            Some("https://openrouter.ai/api/v1")
        );
        assert_eq!(cfg.monitor_model.as_deref(), Some("openai/gpt-6-luna-pro"));
        assert_eq!(
            cfg.monitor_api_key_env.as_deref(),
            Some("OPENROUTER_API_KEY")
        );

        let claude: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(".claude/settings.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(claude["theme"], "dark");
        assert!(claude["hooks"]["Stop"].is_array());
        assert!(dir.join(".agents/hooks.json").exists());

        // Re-running init with all Enters preserves existing provider & model.
        let keep_input = "\n\n\n\n\n\n\n\n";
        let mut reader2 = Cursor::new(keep_input.as_bytes());
        let mut out2 = Vec::new();
        run_init_with_io(&dir, &cfg_path, true, &mut reader2, &mut out2, false)
            .await
            .unwrap();
        let cfg2 = AuditConfig::load_layered(None, &dir);
        assert_eq!(cfg2.monitor_model.as_deref(), Some("openai/gpt-6-luna-pro"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
