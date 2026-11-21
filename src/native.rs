//! macOS only (declared with #[cfg(target_os = "macos")] in main.rs).
//! When sitting at the Mac, hand over to the native pbcopy; over ssh, fall
//! through so the OSC 52 code in main.rs runs.

use std::env;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{self, Command};

const NATIVE: &str = "/usr/bin/pbcopy"; // absolute: can't find ourselves

fn non_empty(var: &str) -> bool {
    env::var_os(var).is_some_and(|v| !v.is_empty())
}

/// True when this shell is reached over ssh. Inside tmux the pane's own
/// environment can be stale, so tmux's session environment is checked first.
fn is_ssh() -> bool {
    if non_empty("TMUX")
        && let Ok(out) = Command::new("tmux")
            .args(["show-environment", "SSH_CONNECTION"])
            .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        let s = s.trim_end();
        if s.starts_with("SSH_CONNECTION=") && s.len() > "SSH_CONNECTION=".len() {
            return true;
        }
        if s == "-SSH_CONNECTION" {
            return false;
        }
    }
    non_empty("SSH_CONNECTION") || non_empty("SSH_TTY")
}

/// Replaces this process with the native pbcopy when appropriate; returns
/// otherwise.
pub fn exec_if_local() {
    if is_ssh() || !Path::new(NATIVE).exists() {
        return;
    }
    // exec only returns on failure
    let err = Command::new(NATIVE).args(env::args_os().skip(1)).exec();
    eprintln!("{NATIVE}: {err}");
    process::exit(1);
}
