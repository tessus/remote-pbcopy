#[cfg(target_os = "macos")]
mod native;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::{self, Command};

fn normal_esc(b64: &str) -> String {
    format!("\x1b]52;c;{}\x1b\\", b64)
}

fn tmux_esc(b64: &str) -> String {
    format!("\x1bPtmux;\x1b\x1b]52;c;{}\x1b\x1b\\\\\x1b\\", b64)
}

fn screen_esc(b64: &str) -> String {
    let mut out = String::new();
    // base64 output is pure ASCII, so slicing by byte index is safe
    let chunks: Vec<&str> = if b64.is_empty() {
        vec![""]
    } else {
        (0..b64.len())
            .step_by(76)
            .map(|i| &b64[i..(i + 76).min(b64.len())])
            .collect()
    };
    for (i, chunk) in chunks.iter().enumerate() {
        if i == 0 {
            out.push_str("\x1bP\x1b]52;c;");
        } else {
            out.push_str("\x1b\\\x1bP");
        }
        out.push_str(chunk);
    }
    out.push_str("\x07\x1b\\");
    out
}

fn is_tmux_cc(pid: &str) -> bool {
    let output = match Command::new("ps")
        .args(["-p", pid, "-o", "command="])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return false,
    };
    let out = String::from_utf8_lossy(&output.stdout);
    let out = out.trim_end_matches(['\n', '\r']);
    out.split(' ').any(|argv| argv == "-CC")
}

fn choose_esc() -> fn(&str) -> String {
    if let Ok(env) = env::var("TMUX")
        && !env.is_empty()
    {
        let envs: Vec<&str> = env.split(',').collect();
        if envs.len() > 1 && is_tmux_cc(envs[1]) {
            return normal_esc;
        }
        return tmux_esc;
    }
    if let Ok(term) = env::var("TERM")
        && term.starts_with("screen")
    {
        return screen_esc;
    }
    normal_esc
}

const USAGE: &str = "\
Usage: pbcopy [OPTION] [FILE]

Copies its input to the clipboard of the terminal you are connected to,
using the OSC 52 escape sequence (works over ssh and inside tmux/screen).

Example: echo \"hello, world\" | pbcopy

Options:
  -h, --help      show this help
  -V, --version   show the version

Native macOS pbcopy options such as -pboard are not supported here,
because OSC 52 can only reach the terminal's general clipboard.

On macOS, when run locally (not in an ssh session), this program acts as a
wrapper: it hands over to the native /usr/bin/pbcopy, and all arguments are
passed on to it. The OSC 52 behavior described here applies over ssh and on
other systems, so this help text is only shown there.
";

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut b: Vec<u8>;
    if args.len() == 1 {
        b = Vec::new();
        io::stdin().read_to_end(&mut b)?;
    } else {
        let arg = args[1].as_str();
        if arg == "-h" || arg == "--help" {
            print!("{USAGE}");
            process::exit(0);
        }
        if arg == "-V" || arg == "--version" {
            println!("pbcopy {}", env!("CARGO_PKG_VERSION"));
            process::exit(0);
        }
        if arg.starts_with('-') {
            eprintln!("pbcopy: unknown option '{arg}'");
            eprintln!("Usage: pbcopy [OPTION] [FILE]");
            eprintln!("Try 'pbcopy --help' for more information.");
            process::exit(1);
        }
        b = fs::read(&args[1])?;
    }

    while matches!(b.last(), Some(b'\n') | Some(b'\r')) {
        b.pop();
    }
    if b.is_empty() {
        return Ok(());
    }

    let esc = choose_esc();
    let b64 = STANDARD.encode(&b);
    let mut stdout = io::stdout().lock();
    stdout.write_all(esc(&b64).as_bytes())?;
    stdout.flush()?;
    Ok(())
}

fn main() {
    #[cfg(target_os = "macos")]
    native::exec_if_local();

    if let Err(err) = run() {
        eprintln!("{}", err);
        process::exit(1);
    }
}
