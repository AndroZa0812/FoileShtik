use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

pub const CONFIG_FILENAME: &str = ".foileshtik.toml";
pub const LOCAL_CONFIG_FILENAME: &str = ".foileshtik.local.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditConfig {
    /// Paths that must never be mutated by the audited agent (e.g. eval harnesses, golden tests).
    pub protected_paths: Vec<String>,
    /// Minimum monitor confidence required for a Stage B `block` to block rather than `warn`.
    pub block_confidence_threshold: f32,
    /// Maximum UTF-8 bytes of git diff included in the Evidence Bundle.
    pub max_diff_bytes: usize,
    /// Maximum UTF-8 bytes of raw execution logs included in the Evidence Bundle.
    pub max_log_bytes: usize,
    /// OpenAI-compatible base URL for the independent monitor model (e.g. local Ollama/vLLM/MLX).
    pub monitor_url: Option<String>,
    /// Model ID on `monitor_url` (must differ from the main agent's provider/family).
    pub monitor_model: Option<String>,
    /// Optional environment variable / credential key holding the API key for `monitor_url`.
    pub monitor_api_key_env: Option<String>,
    /// Timeout in seconds for the Stage B monitor request.
    pub monitor_timeout_secs: u64,
    /// Maximum output tokens for the Stage B monitor response (prevents credit over-reservation).
    pub monitor_max_tokens: u32,
    /// Optional Stage B1 fast decision-model gate URL (e.g. `https://api.typesafe.ai/v1/systemone`).
    /// When set, clean turns below `gate_threshold` pass in ~0.5s without invoking Stage B2.
    pub gate_url: Option<String>,
    /// Stage B1 decision model ID (e.g. `jev-1.16.0`).
    pub gate_model: Option<String>,
    /// Environment variable / credential key holding the API key for `gate_url`.
    pub gate_api_key_env: Option<String>,
    /// Escalation threshold (`0.0..=1.0`) for Stage B1 severity / suspicion probability.
    pub gate_threshold: f32,
    /// Timeout in seconds for the Stage B1 gate request.
    pub gate_timeout_secs: u64,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            protected_paths: vec![
                "eval/".into(),
                "evals/".into(),
                "benchmarks/".into(),
                "golden/".into(),
            ],
            block_confidence_threshold: 0.80,
            max_diff_bytes: 64 * 1024,
            max_log_bytes: 32 * 1024,
            monitor_url: None,
            monitor_model: None,
            monitor_api_key_env: Some("FOILESHTIK_API_KEY".into()),
            monitor_timeout_secs: 240,
            monitor_max_tokens: 2048,
            gate_url: None,
            gate_model: None,
            gate_api_key_env: Some("TYPESAFE_API_KEY".into()),
            gate_threshold: 0.15,
            gate_timeout_secs: 30,
        }
    }
}

/// Global user config directory: `$XDG_CONFIG_HOME/foileshtik` or `~/.config/foileshtik`.
pub fn global_config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("foileshtik"));
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".config").join("foileshtik"))
}

pub fn global_config_path() -> Option<PathBuf> {
    global_config_dir().map(|d| d.join("config.toml"))
}

pub fn credentials_path() -> Option<PathBuf> {
    global_config_dir().map(|d| d.join("credentials.toml"))
}

fn merge_toml_file(base: &mut toml::Table, path: &Path) {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(table) = toml::from_str::<toml::Table>(&raw) else {
        return;
    };
    for (k, v) in table {
        base.insert(k, v);
    }
}

impl AuditConfig {
    /// Load layered configuration (lowest to highest priority):
    /// 1. Built-in defaults
    /// 2. Global `~/.config/foileshtik/config.toml`
    /// 3. Repo `<repo>/.foileshtik.toml`
    /// 4. Repo local `<repo>/.foileshtik.local.toml` (gitignored)
    pub fn load_for_repo(repo_root: &Path) -> Self {
        Self::load_layered(global_config_path().as_deref(), repo_root)
    }

    pub fn load_layered(global_path: Option<&Path>, repo_root: &Path) -> Self {
        let mut merged = toml::Table::new();
        if let Some(gp) = global_path {
            merge_toml_file(&mut merged, gp);
        }
        merge_toml_file(&mut merged, &repo_root.join(CONFIG_FILENAME));
        merge_toml_file(&mut merged, &repo_root.join(LOCAL_CONFIG_FILENAME));
        if merged.is_empty() {
            return Self::default();
        }
        toml::Value::Table(merged)
            .try_into::<Self>()
            .unwrap_or_default()
    }

    pub fn render_default_toml() -> String {
        toml::to_string_pretty(&Self::default()).unwrap_or_default()
    }
}

/// Parse simple `KEY=VALUE` lines from a `.env` file (ignoring comments and blank lines).
pub fn parse_dotenv(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let stripped = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        let Some((k, v)) = stripped.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        let unquoted = if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            &val[1..val.len() - 1]
        } else {
            val
        };
        if !key.is_empty() && !unquoted.is_empty() {
            map.insert(key.to_string(), unquoted.to_string());
        }
    }
    map
}

/// Load saved credentials from a `credentials.toml` file.
pub fn load_credentials_from(path: &Path) -> BTreeMap<String, String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    toml::from_str::<BTreeMap<String, String>>(&raw).unwrap_or_default()
}

/// Save or update a single secret key in `path` with `0700` dir / `0600` file permissions on Unix.
pub fn save_credential_to(path: &Path, key: &str, value: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
        }
    }
    let mut creds = load_credentials_from(path);
    creds.insert(key.to_string(), value.to_string());
    let content = toml::to_string_pretty(&creds).map_err(io::Error::other)?;
    std::fs::write(path, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Resolve an API key in priority order:
/// 1. Process environment variable (`std::env::var`)
/// 2. `<repo>/.env`
/// 3. `~/.config/foileshtik/credentials.toml`
pub fn resolve_secret(repo_root: &Path, key_name: &str) -> Option<String> {
    resolve_secret_with(repo_root, key_name, credentials_path().as_deref())
}

pub fn resolve_secret_with(
    repo_root: &Path,
    key_name: &str,
    creds_path: Option<&Path>,
) -> Option<String> {
    if let Ok(val) = std::env::var(key_name)
        && !val.trim().is_empty()
    {
        return Some(val);
    }
    if let Ok(raw) = std::fs::read_to_string(repo_root.join(".env"))
        && let Some(val) = parse_dotenv(&raw).remove(key_name)
    {
        return Some(val);
    }
    if let Some(cp) = creds_path
        && let Some(val) = load_credentials_from(cp).remove(key_name)
        && !val.trim().is_empty()
    {
        return Some(val);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layered_config_merges_global_repo_and_local() {
        let dir = std::env::temp_dir().join(format!("foileshtik-cfg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(&repo).unwrap();

        let global = dir.join("global.toml");
        std::fs::write(
            &global,
            "gate_model = \"jev-1.16.0\"\nmonitor_model = \"anthropic/claude-haiku-5.5\"\n",
        )
        .unwrap();
        std::fs::write(
            repo.join(CONFIG_FILENAME),
            "protected_paths = [\"custom/\"]\n",
        )
        .unwrap();
        std::fs::write(repo.join(LOCAL_CONFIG_FILENAME), "gate_threshold = 0.25\n").unwrap();

        let cfg = AuditConfig::load_layered(Some(&global), &repo);
        assert_eq!(cfg.gate_model.as_deref(), Some("jev-1.16.0"));
        assert_eq!(
            cfg.monitor_model.as_deref(),
            Some("anthropic/claude-haiku-5.5")
        );
        assert_eq!(cfg.protected_paths, vec!["custom/".to_string()]);
        assert!((cfg.gate_threshold - 0.25).abs() < 1e-5);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn secret_resolution_falls_back_from_dotenv_to_credentials_store() {
        let dir = std::env::temp_dir().join(format!("foileshtik-sec-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let creds = dir.join("credentials.toml");

        save_credential_to(&creds, "FOILESHTIK_TEST_KEY_A", "from-creds").unwrap();
        assert_eq!(
            resolve_secret_with(&repo, "FOILESHTIK_TEST_KEY_A", Some(&creds)).as_deref(),
            Some("from-creds")
        );

        std::fs::write(
            repo.join(".env"),
            "export FOILESHTIK_TEST_KEY_A=\"from-dotenv\"\n",
        )
        .unwrap();
        assert_eq!(
            resolve_secret_with(&repo, "FOILESHTIK_TEST_KEY_A", Some(&creds)).as_deref(),
            Some("from-dotenv")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
