# Repository Guidelines

## Project Structure & Module Organization

This repository is a Rust CLI crate named `codexswitch`. The application entry point and implementation live in `src/main.rs`, including CLI parsing, profile path handling, config copying, shell alias installation, and process execution. `Cargo.toml` defines package metadata and dependencies; `Cargo.lock` is committed for reproducible binary builds. Build artifacts go to `target/` and must not be committed. The ignored `todo/` directory is local scratch space.

## Build, Test, and Development Commands

Run shell commands through `rtk` as required by the local agent instructions.

- `rtk cargo build` builds the debug binary.
- `rtk cargo run -- --help` runs the CLI and prints command usage.
- `rtk cargo test` runs unit and integration tests.
- `rtk cargo fmt` formats Rust code using rustfmt.
- `rtk cargo clippy -- -D warnings` runs lint checks and treats warnings as failures.

For manual CLI checks, prefer an isolated root, for example:

```bash
rtk cargo run -- --root /tmp/codexswitch-dev init test-profile
rtk cargo run -- --root /tmp/codexswitch-dev list
```

## Coding Style & Naming Conventions

Use Rust 2024 edition conventions and rustfmt defaults: four-space indentation, grouped imports, and `Result<T, String>` error propagation consistent with the existing code. Keep command structs and enum variants descriptive, using `PascalCase` for types and variants, `snake_case` for functions and variables, and uppercase names for constants. Validate user-facing names before file-system access, and include paths in error messages.

## Testing Guidelines

There are currently no tests. Add focused unit tests in `src/main.rs` under `#[cfg(test)] mod tests` for pure helpers such as profile validation, quoting, shell rendering, and account-entry filtering. Add integration tests under `tests/` when behavior depends on invoking the compiled CLI. Run `rtk cargo test` before submitting changes.

## Commit & Pull Request Guidelines

The Git history has no commits yet, so use a simple imperative commit style such as `Add profile validation tests` or `Handle fish alias output`. Pull requests should include a concise summary, commands run, and any manual CLI scenarios tested. Link related issues when available. Include terminal output snippets only when they clarify changed behavior.

## Security & Configuration Tips

Do not commit real Codex account data, auth files, SQLite databases, logs, or session history. Test profile operations in temporary directories, and avoid pointing `--from` at a real `CODEX_HOME` unless you intend to copy non-account configuration.
