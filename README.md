# pbcopy

A `pbcopy` for remote sessions. It copies its input to the clipboard of the
terminal you are connected to, using the
[OSC 52](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Operating-System-Commands)
escape sequence. It works over ssh and inside tmux and screen, and needs no
X11 forwarding, clipboard daemon or extra software on the remote machine.

```sh
echo "hello, world" | pbcopy
pbcopy hello-world.txt
```

## How it works

The program writes the base64-encoded input to stdout, wrapped in an escape
sequence. Your local terminal emulator picks it up and puts the text on the
clipboard. The wrapper depends on the environment:

| Environment | Output |
|---|---|
| Plain terminal | `ESC ] 52 ; c ; <base64> ESC \` |
| tmux | the same sequence wrapped in a tmux DCS passthrough |
| tmux in control mode (`-CC`) | plain sequence |
| screen (`TERM` starts with `screen`) | DCS sequence, split into 76-character chunks |

Trailing newlines and carriage returns are stripped, and empty input produces
no output.

## macOS

macOS already ships a native `/usr/bin/pbcopy`, so on a Mac this program acts
as a wrapper:

- **Sitting at the Mac (no ssh session):** it hands over to `/usr/bin/pbcopy`
  and passes all arguments on to it.
- **Connected to the Mac over ssh:** it uses OSC 52, so the text lands on the
  clipboard of the machine you are sitting at.

An ssh session is detected via `SSH_CONNECTION` or `SSH_TTY`. Inside tmux,
tmux's session environment is checked first, because a pane's own environment
can be stale after you re-attach from a different place.

On Linux there is no native `pbcopy`, and OSC 52 is always used.

## Installation

### crates.io

```sh
cargo install remote-pbcopy
```

### Binary releases

See the available binaries on the [releases](https://github.com/tessus/remote-pbcopy/releases/) page.

### Build from source

```sh
git clone https://github.com/tessus/remote-pbcopy.git
cd remote-pbcopy/
cargo install --path .
```

This installs the binary to `~/.cargo/bin`. On a Mac, that directory must
come **before** `/usr/bin` in your `PATH`, otherwise the native `pbcopy`
shadows this one:

```sh
which -a pbcopy     # the first entry should be ~/.cargo/bin/pbcopy
```

If it isn't, add this to `~/.zshenv` (or `~/.zshrc`):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## Usage

```
Usage: pbcopy [OPTION] [FILE]

Options:
  -h, --help      show this help
  -V, --version   show the version
```

- Without arguments, `pbcopy` reads from stdin.
- With a `FILE` argument, it reads that file.
- Native macOS options such as `-pboard` are not supported over OSC 52, which
  can only reach the terminal's general clipboard. Any other argument starting
  with `-` is rejected with an error. A file whose name starts with `-` can
  be passed as `./-name`.

## Requirements

### Your local terminal must allow OSC 52

Many terminals support it, some only after you enable it in their settings
(for example iTerm2: *Settings → General → Selection → Applications in
terminal may access clipboard*). Some don't support it at all, such as the
macOS Terminal.app. Terminals may also limit the size of a clipboard write.

### tmux needs passthrough enabled

Since tmux 3.3, `allow-passthrough` is off by default, and tmux then silently
drops the sequence. Enable it in `~/.tmux.conf` on the machine running tmux:

```
set -g allow-passthrough on
```

Note that this lets any program in a pane send raw escape sequences to your
terminal, including ones printed by untrusted files or logs. Use `on`, not
`all`.

## Tests

```sh
cargo test
```

The tests run the binary with piped stdio and compare the exact bytes it
emits for each `TMUX`/`TERM` combination. They need no terminal and no
clipboard, so they run in CI. They set `SSH_CONNECTION` to force the OSC 52
path, so they also work on macOS, where the binary would otherwise hand over
to the native `pbcopy`.

## Credits

The idea, the escape sequences and the original implementation come from
[skaji/remote-pbcopy](https://github.com/skaji/remote-pbcopy) by Shoichi Kaji,
which exists in Go, Python, and Perl versions.
This Rust version is a rewrite based on it.

Added in this version:

- **macOS wrapper:** hands over to the native `/usr/bin/pbcopy` when run
  locally, and uses OSC 52 over ssh
- **Padded base64**, matching the Python version
- **Longer help text** and clearer errors for unsupported options
- **Tests** that check the exact output bytes for each environment
