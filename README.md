# codexswitch

`codexswitch` is a small Rust CLI for switching between isolated Codex CLI accounts by running Codex with a profile-specific `CODEX_HOME`.

It is useful when you need separate Codex logins, histories, sessions, or configuration roots for different projects, workspaces, or accounts.

## Features

- Create named Codex profiles under `~/.codexswitch/profiles`.
- Run `codex` or any command with `CODEX_HOME` and `CODEX_SQLITE_HOME` set to a selected profile.
- Print shell commands for temporary profile selection.
- Install persistent shell aliases/functions for quick profile launches.
- Copy non-account configuration from an existing Codex home while skipping auth, database, logs, sessions, and history files.

## Install

Build from source:

```bash
cargo build --release
```

Then place the binary on your `PATH`:

```bash
cp target/release/codexswitch ~/.local/bin/
```

During development, run commands through Cargo:

```bash
cargo run -- --help
```

## Quick Start

Create a profile:

```bash
codexswitch init personal
```

Log in to Codex using that profile:

```bash
codexswitch login personal
```

Run Codex with the selected profile:

```bash
codexswitch run personal
```

Run another command with the selected profile environment:

```bash
codexswitch run personal codex --help
```

List profiles:

```bash
codexswitch list
```

Print a profile path:

```bash
codexswitch path personal
```

## Temporary Shell Selection

Print the command that sets `CODEX_HOME` for the current shell:

```bash
codexswitch env personal
```

Apply it in POSIX shells:

```bash
eval "$(codexswitch env personal)"
```

For fish:

```bash
codexswitch env personal --shell fish | source
```

For PowerShell:

```powershell
Invoke-Expression (codexswitch env personal --shell power-shell)
```

## Shell Aliases

Install a persistent shortcut. By default, the alias/function name is `codex-<profile>`:

```bash
codexswitch install-alias personal
```

Reload your shell config using the command printed by `install-alias`, then run:

```bash
codex-personal
```

Use a custom alias name:

```bash
codexswitch install-alias personal --alias cx-personal
```

Choose a shell or config file explicitly:

```bash
codexswitch install-alias personal --shell zsh --config ~/.zshrc
```

## Shell Completions

Generate a completion script for your shell:

```bash
codexswitch completion bash
codexswitch completion zsh
codexswitch completion fish
codexswitch completion powershell
```

Install it in your shell's completion directory. For bash:

```bash
mkdir -p ~/.local/share/bash-completion/completions
codexswitch completion bash > ~/.local/share/bash-completion/completions/codexswitch
```

For zsh:

```bash
mkdir -p ~/.zfunc
codexswitch completion zsh > ~/.zfunc/_codexswitch
```

Then make sure `~/.zfunc` is on `fpath` before `compinit` in your `.zshrc`:

```zsh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit
compinit
```

For fish:

```fish
codexswitch completion fish > ~/.config/fish/completions/codexswitch.fish
```

The generated bash, zsh, and fish completions include dynamic profile-name completion for commands that take a profile, such as `path`, `env`, `run`, `login`, `copy-config`, and `install-alias`.

## Copy Existing Configuration

Create a profile and copy non-account configuration from the default Codex home:

```bash
codexswitch init work --copy-config
```

Copy configuration from a specific source:

```bash
codexswitch init work --copy-config --from /path/to/codex-home
```

Copy into an existing profile:

```bash
codexswitch copy-config work --from /path/to/codex-home
```

Use `--force` to overwrite existing copied files.

Account-specific entries are intentionally skipped, including auth files, Codex databases, logs, sessions, and history files.

## Configuration

By default, profiles are stored in:

```text
~/.codexswitch/profiles/<name>
```

Override the root directory with `--root` or `CODEXSWITCH_HOME`:

```bash
codexswitch --root /tmp/codexswitch-dev init test-profile
CODEXSWITCH_HOME=/tmp/codexswitch-dev codexswitch list
```

Create a profile at an exact Codex home path:

```bash
codexswitch init work --path /path/to/work-codex-home
```

Profile names may contain only letters, numbers, `-`, and `_`.

## Development

This repository uses Rust 2024 edition.

```bash
cargo build
cargo test
cargo fmt
cargo clippy -- -D warnings
```

When working in this repository with the local agent rules, prefix shell commands with `rtk`:

```bash
rtk cargo test
```

## Security Notes

Do not commit real Codex account data, auth files, SQLite databases, logs, sessions, or history. Use temporary directories when testing profile operations.

## License

MIT. See [LICENSE](LICENSE).
