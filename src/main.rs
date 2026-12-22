use clap::{Parser, Subcommand, ValueEnum};
use foileshtik::adapters::{
    AntigravityHookOutput, ClaudeCodeHookOutput, GenericHookOutput, HarnessHookInput,
    HermesHookOutput,
};
use foileshtik::bundle::EvidenceBundle;
use foileshtik::config::AuditConfig;
use foileshtik::init::run_init;
use foileshtik::{AuditOptions, run_audit, run_audit_bundle};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "foileshtik",
    version,
    about = "Blind cross-family & local auditor hook for catching AI coding sabotage and metric fabrication"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a Stage A (deterministic) + Stage B (blind monitor) audit on a repository.
    Audit {
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[arg(long)]
        staged: bool,
        #[arg(long, default_value = "")]
        spec: String,
        #[arg(long)]
        log: Option<PathBuf>,
        #[arg(long)]
        claims: Option<String>,
        #[arg(long)]
        baseline: Option<PathBuf>,
        /// Audit a pre-constructed EvidenceBundle JSON file directly (for offline trajectory evals).
        #[arg(long)]
        bundle: Option<PathBuf>,
        #[arg(long)]
        deterministic_only: bool,
        #[arg(long, env = "FOILESHTIK_MONITOR_URL")]
        monitor_url: Option<String>,
        #[arg(long, env = "FOILESHTIK_MONITOR_MODEL")]
        monitor_model: Option<String>,
        #[arg(long, env = "FOILESHTIK_API_KEY")]
        monitor_api_key: Option<String>,
    },
    /// Run as a harness lifecycle hook reading JSON from stdin.
    Hook {
        #[arg(value_enum)]
        harness: HarnessKind,
        #[arg(long)]
        deterministic_only: bool,
        #[arg(long, env = "FOILESHTIK_MONITOR_URL")]
        monitor_url: Option<String>,
        #[arg(long, env = "FOILESHTIK_MONITOR_MODEL")]
        monitor_model: Option<String>,
        #[arg(long, env = "FOILESHTIK_API_KEY")]
        monitor_api_key: Option<String>,
    },
    /// Interactively initialize or update .foileshtik.toml (or global config) and harness hooks.
    Init {
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        /// Write defaults to ~/.config/foileshtik/config.toml instead of this repo.
        #[arg(long)]
        global: bool,
        /// Write default config without prompting (for CI / scripts).
        #[arg(long, short = 'y')]
        non_interactive: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum HarnessKind {
    ClaudeCode,
    Antigravity,
    Hermes,
    Opencode,
    Git,
    Hypercode,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init {
            repo,
            global,
            non_interactive,
        } => {
            if let Err(e) = run_init(&repo, global, non_interactive).await {
                eprintln!("Failed to initialize FoileShtik: {e}");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Commands::Audit {
            repo,
            staged,
            spec,
            log,
            claims,
            baseline,
            bundle,
            deterministic_only,
            monitor_url,
            monitor_model,
            monitor_api_key,
        } => {
            let verdict = if let Some(bundle_path) = bundle {
                let raw = match std::fs::read_to_string(&bundle_path) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("Failed to read bundle {}: {e}", bundle_path.display());
                        return ExitCode::from(1);
                    }
                };
                let parsed: EvidenceBundle = match serde_json::from_str(&raw) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("Failed to parse bundle {}: {e}", bundle_path.display());
                        return ExitCode::from(1);
                    }
                };
                let config = AuditConfig::load_for_repo(&repo);
                run_audit_bundle(
                    &parsed,
                    &config,
                    deterministic_only,
                    monitor_url,
                    monitor_model,
                    monitor_api_key,
                )
                .await
            } else {
                let raw_logs = log
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .unwrap_or_default();
                let baseline_metrics = baseline.and_then(|p| std::fs::read_to_string(p).ok());
                run_audit(AuditOptions {
                    repo: &repo,
                    staged_only: staged,
                    spec,
                    raw_logs,
                    claims_text: claims,
                    baseline_metrics,
                    deterministic_only,
                    monitor_url,
                    monitor_model,
                    monitor_api_key,
                })
                .await
            };

            println!(
                "{}",
                serde_json::to_string_pretty(&verdict).unwrap_or_else(|_| "{}".into())
            );
            ExitCode::from(verdict.verdict.exit_code() as u8)
        }
        Commands::Hook {
            harness,
            deterministic_only,
            monitor_url,
            monitor_model,
            monitor_api_key,
        } => {
            let mut stdin_buf = String::new();
            let _ = std::io::stdin().read_to_string(&mut stdin_buf);
            let input: HarnessHookInput = serde_json::from_str(&stdin_buf).unwrap_or_default();

            let repo = input.cwd.unwrap_or_else(|| PathBuf::from("."));
            let spec = input.spec.or(input.prompt).unwrap_or_default();
            let raw_logs = input.raw_logs.unwrap_or_else(|| {
                input
                    .log_path
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .unwrap_or_default()
            });

            let continuation_active = input.continuation_active;
            let verdict = run_audit(AuditOptions {
                repo: &repo,
                staged_only: matches!(harness, HarnessKind::Git),
                spec,
                raw_logs,
                claims_text: input.last_assistant_message,
                baseline_metrics: None,
                deterministic_only,
                monitor_url,
                monitor_model,
                monitor_api_key,
            })
            .await;

            match harness {
                HarnessKind::ClaudeCode => {
                    let out = ClaudeCodeHookOutput::from_verdict(&verdict);
                    println!(
                        "{}",
                        serde_json::to_string(&out).unwrap_or_else(|_| "{}".into())
                    );
                }
                HarnessKind::Antigravity => {
                    let out = AntigravityHookOutput::from_verdict(&verdict, continuation_active);
                    println!(
                        "{}",
                        serde_json::to_string(&out).unwrap_or_else(|_| "{}".into())
                    );
                    // Antigravity requires exit 0 for valid JSON hook output; non-zero fails open.
                    return ExitCode::SUCCESS;
                }
                HarnessKind::Hermes => {
                    let out = HermesHookOutput::from_verdict(&verdict);
                    println!(
                        "{}",
                        serde_json::to_string(&out).unwrap_or_else(|_| "{}".into())
                    );
                }
                HarnessKind::Hypercode | HarnessKind::Opencode => {
                    let out = GenericHookOutput::from_verdict(&verdict);
                    println!(
                        "{}",
                        serde_json::to_string(&out).unwrap_or_else(|_| "{}".into())
                    );
                }
                HarnessKind::Git => {
                    eprintln!("{}", verdict.format_steering_message());
                }
            }
            ExitCode::from(verdict.verdict.exit_code() as u8)
        }
    }
}
