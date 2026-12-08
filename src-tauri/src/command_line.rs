use std::env;
use std::io;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

use clap::Parser;
use clap::Subcommand;
use serde::Serialize;

use crate::app_paths;
use crate::store;
use crate::utils;

mod agy;
pub(crate) mod codex;

const CLI_COMMANDS: &[&str] = &["codex", "agy"];

#[derive(Debug, Parser)]
#[command(name = "ctools", version, about = "Codex and agy account manager")]
struct CliArgs {
    #[arg(long, global = true, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Manage Codex accounts, CODEX_HOME bindings, and local history.
    Codex(codex::CodexArgs),
    /// Manage Antigravity CLI (agy) accounts.
    Agy {
        #[command(subcommand)]
        command: agy::AgyCommand,
    },
}

pub(crate) fn try_run_from_env() -> bool {
    let args = env::args_os().collect::<Vec<_>>();
    if !is_cli_invocation(&args) {
        return false;
    }

    let code = run_from_os_args(args);
    std::process::exit(code);
}

pub(crate) fn run_from_env_or_exit() -> ! {
    let code = run_from_os_args(env::args_os().collect());
    std::process::exit(code);
}

fn is_cli_invocation(args: &[std::ffi::OsString]) -> bool {
    let Some(first) = args.get(1).and_then(|value| value.to_str()) else {
        return false;
    };

    first == "cli"
        || first == "--help"
        || first == "-h"
        || first == "--version"
        || first == "-V"
        || CLI_COMMANDS.contains(&first)
}

fn run_from_os_args(args: Vec<std::ffi::OsString>) -> i32 {
    let normalized_args = normalize_cli_args(args);
    let parsed = match CliArgs::try_parse_from(normalized_args) {
        Ok(value) => value,
        Err(error) => {
            let _ = error.print();
            return i32::from(error.exit_code());
        }
    };
    match run_cli(parsed) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

fn run_cli(args: CliArgs) -> Result<(), String> {
    let store_path = resolve_store_path(args.data_dir.as_deref())?;
    match args.command {
        CliCommand::Codex(codex_args) => codex::run(codex_args, &store_path, args.json),
        CliCommand::Agy { command } => agy::run(command, &store_path, args.json),
    }
}

fn normalize_cli_args(mut args: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    if args.get(1).and_then(|value| value.to_str()) == Some("cli") {
        args.remove(1);
    }
    args
}

fn resolve_store_path(data_dir: Option<&Path>) -> Result<PathBuf, String> {
    let data_dir = match data_dir {
        Some(path) => path.to_path_buf(),
        None => app_paths::app_data_dir_without_tauri()?,
    };
    Ok(store::account_store_path_from_data_dir(&data_dir))
}

fn confirm_account_deletion(
    label: &str,
    account_id: &str,
    interactive: bool,
) -> Result<(), String> {
    if !interactive {
        return Err("非交互终端删除账号需要显式传入 --yes 确认".to_string());
    }
    print!(
        "确认删除账号 {} ({})? [y/N]: ",
        label,
        utils::short_account(account_id)
    );
    io::stdout()
        .flush()
        .map_err(|error| format!("刷新终端输出失败: {error}"))?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|error| format!("读取终端输入失败: {error}"))?;
    if matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("已取消删除".to_string())
    }
}

fn print_json<T: Serialize + ?Sized>(value: &T) -> Result<(), String> {
    let serialized = serde_json::to_string_pretty(value)
        .map_err(|error| format!("序列化 JSON 失败: {error}"))?;
    println!("{serialized}");
    Ok(())
}

fn truncate_cell(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let mut text = value.chars().take(keep).collect::<String>();
    text.push('…');
    text
}

#[cfg(test)]
mod tests {
    use super::confirm_account_deletion;
    use super::is_cli_invocation;
    use super::CliArgs;
    use clap::Parser;
    use std::ffi::OsString;

    #[test]
    fn detects_direct_and_prefixed_cli_invocations() {
        for first in ["cli", "codex", "agy", "--help", "--version"] {
            assert!(is_cli_invocation(&[
                OsString::from("codex-tools"),
                OsString::from(first),
            ]));
        }
        assert!(!is_cli_invocation(&[
            OsString::from("codex-tools"),
            OsString::from("list"),
        ]));
        assert!(!is_cli_invocation(&[OsString::from("codex-tools")]));
    }

    #[test]
    fn codex_and_agy_commands_parse_under_their_own_subcommands() {
        for args in [
            vec![
                "ctools",
                "codex",
                "--codex-home",
                "/synthetic/codex",
                "switch",
                "b",
                "--preserve-local-projects",
                "--dry-run",
            ],
            vec![
                "ctools",
                "codex",
                "switch",
                "b",
                "--preserve-local-projects",
                "--accept-project-merge",
                "--preview-fingerprint",
                "synthetic",
                "--codex-home",
                "/synthetic/codex",
            ],
            vec!["ctools", "codex", "projects", "recover"],
            vec!["ctools", "--json", "codex", "list"],
            vec!["ctools", "agy", "list", "--json"],
            vec!["ctools", "agy", "import", "--label", "work"],
            vec!["ctools", "agy", "switch", "work"],
            vec!["ctools", "agy", "delete", "2", "--yes"],
        ] {
            assert!(CliArgs::try_parse_from(&args).is_ok(), "{args:?}");
        }
        for args in [
            vec!["ctools", "list"],
            vec!["ctools", "agy", "--codex-home", "/synthetic/codex", "list"],
        ] {
            assert!(CliArgs::try_parse_from(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn delete_account_requires_yes_in_non_interactive_terminal() {
        let error = confirm_account_deletion("alpha", "acct-alpha-0001", false)
            .expect_err("non-interactive delete should require --yes");
        assert!(error.contains("--yes"));
    }
}
