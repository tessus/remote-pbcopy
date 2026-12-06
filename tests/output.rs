//! CI-friendly tests: run the binary with piped stdio and compare the exact
//! bytes it emits for each TMUX/TERM combination. No tty or clipboard needed.

use std::io::Write;
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_pbcopy");

/// A Command for the binary that always takes the OSC 52 path, even on macOS
/// (where it would otherwise exec the native pbcopy when not in an ssh session).
fn cmd() -> Command {
    let mut c = Command::new(BIN);
    c.env("SSH_CONNECTION", "test")
        .env_remove("TMUX")
        .env_remove("STY")
        .env("TERM", "xterm-256color");
    c
}

/// Runs the binary with piped stdio, plus extra environment variables.
fn run(input: &[u8], envs: &[(&str, &str)]) -> Output {
    let mut c = cmd();
    c.envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(input: &[u8], envs: &[(&str, &str)]) -> Vec<u8> {
    let out = run(input, envs);
    assert!(out.status.success(), "exit status {}", out.status);
    out.stdout
}

#[test]
fn plain_uses_osc52_with_padding() {
    // "hello" is 5 bytes, so the base64 needs one "=" of padding.
    assert_eq!(stdout(b"hello\n", &[]), b"\x1b]52;c;aGVsbG8=\x1b\\");
}

#[test]
fn trailing_newlines_and_carriage_returns_are_trimmed() {
    assert_eq!(stdout(b"hello\r\n\n\r", &[]), b"\x1b]52;c;aGVsbG8=\x1b\\");
}

#[test]
fn utf8_is_encoded_as_bytes() {
    assert_eq!(
        stdout("안녕하세요\n".as_bytes(), &[]),
        b"\x1b]52;c;7JWI64WV7ZWY7IS47JqU\x1b\\"
    );
}

#[test]
fn empty_input_produces_no_output() {
    assert!(stdout(b"", &[]).is_empty());
    assert!(stdout(b"\n\r\n", &[]).is_empty());
}

#[test]
fn tmux_uses_dcs_passthrough() {
    // The pid doesn't exist, so `ps` fails and it is not treated as `tmux -CC`.
    let got = stdout(b"hello\n", &[("TMUX", "/tmp/tmux-0/default,99999999,0")]);
    assert_eq!(got, b"\x1bPtmux;\x1b\x1b]52;c;aGVsbG8=\x1b\x1b\\\\\x1b\\");
}

#[test]
fn tmux_without_pid_field_uses_dcs_passthrough() {
    let got = stdout(b"hello\n", &[("TMUX", "/tmp/tmux-0/default")]);
    assert_eq!(got, b"\x1bPtmux;\x1b\x1b]52;c;aGVsbG8=\x1b\x1b\\\\\x1b\\");
}

#[test]
fn screen_short_payload_is_a_single_chunk() {
    let got = stdout(b"hello\n", &[("TERM", "screen-256color")]);
    assert_eq!(got, b"\x1bP\x1b]52;c;aGVsbG8=\x07\x1b\\");
}

#[test]
fn screen_splits_at_76_chars() {
    // 60 x 'a' -> 80 base64 chars: one 76-char chunk plus a 4-char chunk.
    let input = "a".repeat(60) + "\n";
    let got = stdout(input.as_bytes(), &[("TERM", "screen")]);
    let expected = format!(
        "\x1bP\x1b]52;c;{}\x1b\\\x1bP{}\x07\x1b\\",
        "YWFh".repeat(19),
        "YWFh"
    );
    assert_eq!(got, expected.as_bytes());
}

#[test]
fn screen_exactly_76_chars_is_a_single_chunk() {
    // 57 x 'a' -> exactly 76 base64 chars, so no second chunk.
    let input = "a".repeat(57) + "\n";
    let got = stdout(input.as_bytes(), &[("TERM", "screen")]);
    let expected = format!("\x1bP\x1b]52;c;{}\x07\x1b\\", "YWFh".repeat(19));
    assert_eq!(got, expected.as_bytes());
}

#[test]
fn tmux_takes_precedence_over_screen_term() {
    let got = stdout(
        b"hello\n",
        &[
            ("TMUX", "/tmp/tmux-0/default,99999999,0"),
            ("TERM", "screen"),
        ],
    );
    assert!(got.starts_with(b"\x1bPtmux;"));
}

#[test]
fn reads_from_file_argument() {
    let path = std::env::temp_dir().join(format!("pbcopy-test-{}.txt", std::process::id()));
    std::fs::write(&path, "hello\n").unwrap();
    let out = cmd().arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(out.status.success());
    assert_eq!(out.stdout, b"\x1b]52;c;aGVsbG8=\x1b\\");
}

#[test]
fn missing_file_fails_with_message_on_stderr() {
    let out = cmd().arg("/nonexistent/pbcopy-test").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}

#[test]
fn help_prints_usage_and_exits_0() {
    for flag in ["-h", "--help"] {
        let out = cmd().arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stdout.starts_with(b"Usage:"));
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn unknown_options_fail_with_short_error_on_stderr() {
    for flag in ["-pboard", "-help", "-x"] {
        let out = cmd().arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(flag) && err.contains("--help"));
    }
}

#[test]
fn version_prints_name_and_version_and_exits_0() {
    for flag in ["-V", "--version"] {
        let out = cmd().arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(
            out.stdout,
            format!("pbcopy {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
        );
        assert!(out.stderr.is_empty());
    }
}
