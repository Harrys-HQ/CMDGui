use cmdgui_shared::{CliProfile, ShellKind};
use portable_pty::CommandBuilder;
use std::path::Path;

use crate::cli::resolve_program_in_path;

/// Resolves a `ShellKind` to an executable path or command name on the host OS.
pub fn resolve_shell_command(shell: ShellKind) -> String {
    if cfg!(target_os = "windows") {
        let system_root = std::env::var("SystemRoot")
            .or_else(|_| std::env::var("windir"))
            .unwrap_or_else(|_| r"C:\Windows".to_string());

        match shell {
            ShellKind::PowerShell => {
                let pwsh7 = r"C:\Program Files\PowerShell\7\pwsh.exe";
                if Path::new(pwsh7).exists() {
                    pwsh7.to_string()
                } else {
                    format!(r"{system_root}\System32\WindowsPowerShell\v1.0\powershell.exe")
                }
            }
            ShellKind::Cmd => format!(r"{system_root}\System32\cmd.exe"),
            ShellKind::Bash => {
                let git_bash = r"C:\Program Files\Git\bin\bash.exe";
                if Path::new(git_bash).exists() {
                    git_bash.to_string()
                } else {
                    "bash.exe".to_string()
                }
            }
            ShellKind::Wsl => "wsl.exe".to_string(),
        }
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "sh".to_string())
    }
}

fn apply_common_env(cmd: &mut CommandBuilder, cwd: Option<&str>) {
    if let Some(dir) = cwd
        && !dir.trim().is_empty()
        && Path::new(dir).exists()
    {
        cmd.cwd(dir);
    }

    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("FORCE_COLOR", "1");
    cmd.env("LANG", "en_US.UTF-8");
    cmd.env("LC_ALL", "en_US.UTF-8");
    cmd.env("PYTHONIOENCODING", "utf-8");
}

/// Builds a `CommandBuilder` with inherited environment, UTF-8/TrueColor caps, and optional CWD.
pub fn build_command(shell: ShellKind, cwd: Option<&str>) -> CommandBuilder {
    let shell_cmd = resolve_shell_command(shell);
    let mut cmd = CommandBuilder::new(shell_cmd);
    apply_common_env(&mut cmd, cwd);
    cmd
}

/// Builds a `CommandBuilder` for launching a `CliProfile` directly inside the PTY.
/// Handles Windows `.cmd`/`.bat` shims (via `cmd.exe /C`) and `.ps1` scripts (via PowerShell).
pub fn build_cli_command(
    shell: ShellKind,
    cli: &CliProfile,
    yolo_mode: bool,
    cwd: Option<&str>,
) -> CommandBuilder {
    let resolved = resolve_program_in_path(&cli.program).unwrap_or_else(|| cli.program.clone());
    let mut all_args = cli.args.clone();
    if yolo_mode {
        all_args.extend(cli.yolo_args.iter().cloned());
    }

    let lower = resolved.to_ascii_lowercase();
    let mut cmd = if cfg!(target_os = "windows") && (lower.ends_with(".cmd") || lower.ends_with(".bat"))
    {
        let mut c = CommandBuilder::new(resolve_shell_command(ShellKind::Cmd));
        c.arg("/C");
        c.arg(&resolved);
        for arg in &all_args {
            c.arg(arg);
        }
        c
    } else if cfg!(target_os = "windows") && lower.ends_with(".ps1") {
        let _ = shell;
        let ps = resolve_shell_command(ShellKind::PowerShell);
        let mut c = CommandBuilder::new(ps);
        c.args(["-NoLogo", "-ExecutionPolicy", "Bypass", "-File", &resolved]);
        for arg in &all_args {
            c.arg(arg);
        }
        c
    } else {
        let mut c = CommandBuilder::new(&resolved);
        for arg in &all_args {
            c.arg(arg);
        }
        c
    };

    apply_common_env(&mut cmd, cwd);
    for (key, value) in &cli.env {
        cmd.env(key, value);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_shell_command_returns_non_empty_for_all_kinds() {
        for kind in [
            ShellKind::PowerShell,
            ShellKind::Cmd,
            ShellKind::Bash,
            ShellKind::Wsl,
        ] {
            let cmd = resolve_shell_command(kind);
            assert!(!cmd.trim().is_empty(), "empty command for {kind:?}");
        }
    }

    #[test]
    fn build_cli_command_applies_yolo_args_and_env() {
        let profile = CliProfile::new("claude", "Claude Code", "claude")
            .with_yolo_args(vec!["--dangerously-skip-permissions".to_string()])
            .with_env(vec![("ANTHROPIC_LOG".to_string(), "info".to_string())]);
        let cmd = build_cli_command(ShellKind::PowerShell, &profile, true, None);
        let args: Vec<String> = cmd
            .get_argv()
            .iter()
            .map(|s| s.to_string_lossy().to_string())
            .collect();
        assert!(args.iter().any(|a| a == "--dangerously-skip-permissions"));
    }
}
