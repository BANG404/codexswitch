use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};

const DEFAULT_CODEX_DIR: &str = ".codex";
const DEFAULT_SWITCH_DIR: &str = ".codexswitch";
const PROFILES_DIR: &str = "profiles";

const ACCOUNT_FILES: &[&str] = &[
    "auth.json",
    "auth.json.lock",
    "codex.db",
    "codex.db-shm",
    "codex.db-wal",
    "codex.sqlite",
    "codex.sqlite-shm",
    "codex.sqlite-wal",
    "history.jsonl",
];

const ACCOUNT_DIRS: &[&str] = &["logs", "sessions"];

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Switch between isolated Codex CLI accounts with CODEX_HOME."
)]
struct Cli {
    /// Directory that stores codexswitch profiles.
    #[arg(long, global = true, env = "CODEXSWITCH_HOME")]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Create a profile directory for a Codex account.
    Init(InitArgs),
    /// List profile names and paths.
    List,
    /// Print the profile's CODEX_HOME path.
    Path(ProfileArgs),
    /// Print a shell command that selects a profile in the current shell.
    Env(EnvArgs),
    /// Run a command with CODEX_HOME set to the selected profile.
    Run(RunArgs),
    /// Run `codex login` with CODEX_HOME set to the selected profile.
    Login(ProfileArgs),
    /// Copy non-account Codex configuration into a profile.
    CopyConfig(CopyConfigArgs),
    /// Install a persistent shell shortcut for a profile.
    InstallAlias(InstallAliasArgs),
    /// Remove a codexswitch-managed persistent shell shortcut.
    UninstallAlias(UninstallAliasArgs),
    /// Generate shell completion script.
    Completion(CompletionArgs),
    /// Install shell completion script.
    InstallCompletion(InstallCompletionArgs),
    /// Remove an installed shell completion script.
    UninstallCompletion(UninstallCompletionArgs),
}

#[derive(Debug, Args)]
struct ProfileArgs {
    /// Profile name.
    name: String,
}

#[derive(Debug, Args)]
struct InitArgs {
    /// Profile name.
    name: String,

    /// Use this exact directory as CODEX_HOME instead of the default profile path.
    #[arg(long)]
    path: Option<PathBuf>,

    /// Copy non-account configuration from the current/default Codex home.
    #[arg(long)]
    copy_config: bool,

    /// Source Codex home for --copy-config.
    #[arg(long)]
    from: Option<PathBuf>,

    /// Overwrite existing copied config files.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct EnvArgs {
    /// Profile name.
    name: String,

    /// Shell syntax to print.
    #[arg(long, value_enum, default_value_t = EnvShell::Auto)]
    shell: EnvShell,
}

#[derive(Debug, Args)]
struct RunArgs {
    /// Profile name.
    name: String,

    /// Command and arguments to run. Defaults to `codex`.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<OsString>,
}

#[derive(Debug, Args)]
struct CopyConfigArgs {
    /// Destination profile name.
    name: String,

    /// Source Codex home. Defaults to CODEX_HOME or ~/.codex.
    #[arg(long)]
    from: Option<PathBuf>,

    /// Overwrite existing copied config files.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct InstallAliasArgs {
    /// Profile name.
    name: String,

    /// Alias/function name to install. Defaults to codex-<profile>.
    #[arg(long)]
    alias: Option<String>,

    /// Shell config syntax and default config file to use.
    #[arg(long, value_enum, default_value_t = EnvShell::Auto)]
    shell: EnvShell,

    /// Config file to update instead of the shell default.
    #[arg(long)]
    config: Option<PathBuf>,

    /// Replace an existing codexswitch-managed alias block.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct UninstallAliasArgs {
    /// Profile name used to derive the default alias name.
    name: String,

    /// Alias/function name to remove. Defaults to codex-<profile>.
    #[arg(long)]
    alias: Option<String>,

    /// Shell config syntax and default config file to use.
    #[arg(long, value_enum, default_value_t = EnvShell::Auto)]
    shell: EnvShell,

    /// Config file to update instead of the shell default.
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct CompletionArgs {
    /// Shell to generate completions for.
    #[arg(value_enum)]
    shell: Shell,
}

#[derive(Debug, Args)]
struct InstallCompletionArgs {
    /// Shell to install completions for. Defaults to the current shell.
    #[arg(value_enum)]
    shell: Option<Shell>,

    /// Completion file to update instead of the shell default.
    #[arg(long)]
    path: Option<PathBuf>,

    /// Replace an existing completion file.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct UninstallCompletionArgs {
    /// Shell completion to remove. Defaults to the current shell.
    #[arg(value_enum)]
    shell: Option<Shell>,

    /// Completion file to remove instead of the shell default.
    #[arg(long)]
    path: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum EnvShell {
    Auto,
    Bash,
    Zsh,
    Fish,
    PowerShell,
    Cmd,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<u8, String> {
    if let Some(root) = complete_profiles_root()? {
        return print_profile_names(&root.join(PROFILES_DIR)).map(|()| 0);
    }

    let cli = Cli::parse();
    let root = cli.root.map(Ok).unwrap_or_else(default_switch_home)?;
    let profiles_root = root.join(PROFILES_DIR);

    match cli.command {
        Commands::Init(args) => {
            validate_profile_name(&args.name)?;
            let profile_home = args
                .path
                .unwrap_or_else(|| profile_path(&profiles_root, &args.name));
            fs::create_dir_all(&profile_home).map_err(|err| {
                format!(
                    "failed to create profile directory {}: {err}",
                    profile_home.display()
                )
            })?;

            if args.copy_config {
                let source = args.from.map(Ok).unwrap_or_else(default_codex_home)?;
                copy_non_account_config(&source, &profile_home, args.force)?;
            }

            println!("{} {}", args.name, profile_home.display());
            Ok(0)
        }
        Commands::List => {
            fs::create_dir_all(&profiles_root).map_err(|err| {
                format!(
                    "failed to create profiles directory {}: {err}",
                    profiles_root.display()
                )
            })?;
            let mut entries = read_profiles(&profiles_root)?;
            entries.sort_by(|left, right| left.0.cmp(&right.0));

            if entries.is_empty() {
                println!("no profiles in {}", profiles_root.display());
            } else {
                for (name, path) in entries {
                    println!("{name}\t{}", path.display());
                }
            }
            Ok(0)
        }
        Commands::Path(args) => {
            validate_profile_name(&args.name)?;
            let path = profile_path(&profiles_root, &args.name);
            require_profile(&path, &args.name)?;
            println!("{}", path.display());
            Ok(0)
        }
        Commands::Env(args) => {
            validate_profile_name(&args.name)?;
            let path = profile_path(&profiles_root, &args.name);
            require_profile(&path, &args.name)?;
            println!("{}", env_command(resolve_shell(args.shell), &path));
            Ok(0)
        }
        Commands::Run(args) => {
            validate_profile_name(&args.name)?;
            let path = profile_path(&profiles_root, &args.name);
            require_profile(&path, &args.name)?;
            run_with_codex_home(&path, args.command)
        }
        Commands::Login(args) => {
            validate_profile_name(&args.name)?;
            let path = profile_path(&profiles_root, &args.name);
            require_profile(&path, &args.name)?;
            run_with_codex_home(
                &path,
                vec![OsString::from("codex"), OsString::from("login")],
            )
        }
        Commands::CopyConfig(args) => {
            validate_profile_name(&args.name)?;
            let destination = profile_path(&profiles_root, &args.name);
            require_profile(&destination, &args.name)?;
            let source = args.from.map(Ok).unwrap_or_else(default_codex_home)?;
            copy_non_account_config(&source, &destination, args.force)?;
            println!(
                "copied non-account config from {} to {}",
                source.display(),
                destination.display()
            );
            Ok(0)
        }
        Commands::InstallAlias(args) => {
            validate_profile_name(&args.name)?;
            let path = profile_path(&profiles_root, &args.name);
            require_profile(&path, &args.name)?;
            install_alias(args)
        }
        Commands::UninstallAlias(args) => {
            validate_profile_name(&args.name)?;
            uninstall_alias(args)
        }
        Commands::Completion(args) => {
            print_completion(args.shell)?;
            Ok(0)
        }
        Commands::InstallCompletion(args) => {
            install_completion(args)?;
            Ok(0)
        }
        Commands::UninstallCompletion(args) => {
            uninstall_completion(args)?;
            Ok(0)
        }
    }
}

fn complete_profiles_root() -> Result<Option<PathBuf>, String> {
    let mut args = env::args_os().skip(1);
    let mut root = None;

    while let Some(arg) = args.next() {
        if arg == "__complete-profiles" {
            return root.map(Ok).unwrap_or_else(default_switch_home).map(Some);
        }

        if arg == "--root" {
            let value = args
                .next()
                .ok_or_else(|| "--root requires a value".to_string())?;
            root = Some(PathBuf::from(value));
        } else if let Some(value) = arg.to_str().and_then(|value| value.strip_prefix("--root=")) {
            root = Some(PathBuf::from(value));
        }
    }

    Ok(None)
}

fn print_completion(shell: Shell) -> Result<(), String> {
    let stdout = io::stdout();
    let mut stdout = stdout.lock();
    write_completion(shell, &mut stdout)
}

fn write_completion(shell: Shell, writer: &mut impl Write) -> Result<(), String> {
    let mut command = Cli::command();
    generate(shell, &mut command, "codexswitch", writer);
    write_profile_completion_extension(shell, writer)
}

fn write_profile_completion_extension(shell: Shell, writer: &mut impl Write) -> Result<(), String> {
    match shell {
        Shell::Bash => write!(
            writer,
            r#"

_codexswitch_profile_aware() {{
    local cur="${{COMP_WORDS[COMP_CWORD]}}"
    local subcommand="${{COMP_WORDS[1]}}"

    case "$subcommand" in
        path|env|run|login|copy-config|install-alias|uninstall-alias)
            if [[ $COMP_CWORD -eq 2 ]]; then
                COMPREPLY=($(compgen -W "$(codexswitch __complete-profiles 2>/dev/null)" -- "$cur"))
                return
            fi
            ;;
    esac

    _codexswitch "$@"
}}

complete -F _codexswitch_profile_aware -o bashdefault -o default codexswitch
"#
        ),
        Shell::Zsh => write!(
            writer,
            r#"

_codexswitch_profile_aware() {{
    local -a profile_commands profiles
    profile_commands=(path env run login copy-config install-alias uninstall-alias)

    if (( CURRENT == 3 )) && [[ " ${{profile_commands[*]}} " == *" ${{words[2]}} "* ]]; then
        profiles=("${{(@f)$(codexswitch __complete-profiles 2>/dev/null)}}")
        _describe 'profile' profiles && return
    fi

    _codexswitch "$@"
}}

compdef _codexswitch_profile_aware codexswitch
"#
        ),
        Shell::Fish => write!(
            writer,
            r#"

function __codexswitch_profiles
    codexswitch __complete-profiles 2>/dev/null
end

function __codexswitch_needs_profile
    set -l tokens (commandline -opc)
    test (count $tokens) -eq 2; or return 1
    contains -- $tokens[2] path env run login copy-config install-alias uninstall-alias
end

complete -c codexswitch -n "__codexswitch_needs_profile" -a "(__codexswitch_profiles)" -d "Profile"
"#
        ),
        Shell::Elvish | Shell::PowerShell => Ok(()),
        _ => Ok(()),
    }
    .map_err(|err| format!("failed to write completion script: {err}"))
}

fn print_profile_names(profiles_root: &Path) -> Result<(), String> {
    if !profiles_root.is_dir() {
        return Ok(());
    }

    let mut profiles = read_profiles(profiles_root)?;
    profiles.sort_by(|left, right| left.0.cmp(&right.0));
    for (name, _) in profiles {
        println!("{name}");
    }

    Ok(())
}

fn install_completion(args: InstallCompletionArgs) -> Result<(), String> {
    let shell = args.shell.map(Ok).unwrap_or_else(detect_completion_shell)?;
    let path = args
        .path
        .map(Ok)
        .unwrap_or_else(|| default_completion_path(shell))?;

    if path.exists() && !args.force {
        return Err(format!(
            "{} already exists; rerun with --force to overwrite",
            path.display()
        ));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create directory {}: {err}", parent.display()))?;
    }

    let mut completion = Vec::new();
    write_completion(shell, &mut completion)?;
    fs::write(&path, completion)
        .map_err(|err| format!("failed to write completion file {}: {err}", path.display()))?;

    println!("installed {shell} completion in {}", path.display());
    println!("{}", completion_reload_hint(shell));
    Ok(())
}

fn uninstall_completion(args: UninstallCompletionArgs) -> Result<(), String> {
    let shell = args.shell.map(Ok).unwrap_or_else(detect_completion_shell)?;
    let path = args
        .path
        .map(Ok)
        .unwrap_or_else(|| default_completion_path(shell))?;

    match fs::remove_file(&path) {
        Ok(()) => {
            println!("removed {shell} completion from {}", path.display());
            println!("{}", completion_reload_hint(shell));
            Ok(())
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Err(format!(
            "completion file does not exist: {}",
            path.display()
        )),
        Err(err) => Err(format!(
            "failed to remove completion file {}: {err}",
            path.display()
        )),
    }
}

fn detect_completion_shell() -> Result<Shell, String> {
    if cfg!(windows) {
        return Ok(Shell::PowerShell);
    }

    let shell = env::var_os("SHELL").ok_or_else(|| {
        "could not determine current shell; pass bash, zsh, fish, powershell, or elvish".to_string()
    })?;
    let shell_name = Path::new(&shell)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            format!(
                "could not determine shell from SHELL={}; pass bash, zsh, fish, powershell, or elvish",
                shell.to_string_lossy()
            )
        })?;

    parse_completion_shell_name(shell_name).ok_or_else(|| {
        format!(
            "unsupported shell detected from SHELL={}; pass bash, zsh, fish, powershell, or elvish",
            shell.to_string_lossy()
        )
    })
}

fn parse_completion_shell_name(name: &str) -> Option<Shell> {
    match name.to_ascii_lowercase().as_str() {
        "bash" => Some(Shell::Bash),
        "zsh" => Some(Shell::Zsh),
        "fish" => Some(Shell::Fish),
        "pwsh" | "powershell" | "powershell.exe" | "pwsh.exe" => Some(Shell::PowerShell),
        "elvish" => Some(Shell::Elvish),
        _ => None,
    }
}

fn default_completion_path(shell: Shell) -> Result<PathBuf, String> {
    let home =
        home_dir().ok_or_else(|| "could not determine home directory; pass --path".to_string())?;
    match shell {
        Shell::Bash => Ok(home
            .join(".local")
            .join("share")
            .join("bash-completion")
            .join("completions")
            .join("codexswitch")),
        Shell::Zsh => Ok(home.join(".zfunc").join("_codexswitch")),
        Shell::Fish => Ok(home
            .join(".config")
            .join("fish")
            .join("completions")
            .join("codexswitch.fish")),
        Shell::PowerShell if cfg!(windows) => Ok(home
            .join("Documents")
            .join("PowerShell")
            .join("codexswitch-completion.ps1")),
        Shell::PowerShell => Ok(home
            .join(".config")
            .join("powershell")
            .join("codexswitch-completion.ps1")),
        Shell::Elvish => Ok(home
            .join(".config")
            .join("elvish")
            .join("lib")
            .join("codexswitch-completion.elv")),
        _ => Err(format!("unsupported shell for installation: {shell}")),
    }
}

fn completion_reload_hint(shell: Shell) -> String {
    match shell {
        Shell::Bash => "reload with: exec bash, or open a new shell".to_string(),
        Shell::Zsh => {
            "add `fpath=(~/.zfunc $fpath)` before `compinit`, then reload zsh".to_string()
        }
        Shell::Fish => "reload with: exec fish, or open a new shell".to_string(),
        Shell::PowerShell => {
            "source the generated script from your PowerShell profile, then reload".to_string()
        }
        Shell::Elvish => "source the generated script from your Elvish rc, then reload".to_string(),
        _ => "open a new shell".to_string(),
    }
}

fn profile_path(profiles_root: &Path, name: &str) -> PathBuf {
    profiles_root.join(name)
}

fn validate_profile_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));

    if valid {
        Ok(())
    } else {
        Err("profile name must contain only letters, numbers, '-' or '_'".to_string())
    }
}

fn require_profile(path: &Path, name: &str) -> Result<(), String> {
    if path.is_dir() {
        Ok(())
    } else {
        Err(format!(
            "profile '{name}' does not exist; create it with `codexswitch init {name}`"
        ))
    }
}

fn read_profiles(profiles_root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut profiles = Vec::new();
    let entries = fs::read_dir(profiles_root).map_err(|err| {
        format!(
            "failed to read profiles directory {}: {err}",
            profiles_root.display()
        )
    })?;

    for entry in entries {
        let entry = entry.map_err(|err| format!("failed to read profile entry: {err}"))?;
        let file_type = entry
            .file_type()
            .map_err(|err| format!("failed to read profile metadata: {err}"))?;
        if file_type.is_dir() {
            profiles.push((
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            ));
        }
    }

    Ok(profiles)
}

fn install_alias(args: InstallAliasArgs) -> Result<u8, String> {
    let shell = resolve_shell(args.shell);
    if matches!(shell, EnvShell::Cmd) {
        return Err(
            "persistent cmd.exe aliases are not supported; use --shell powershell on Windows"
                .to_string(),
        );
    }

    let alias = args.alias.unwrap_or_else(|| format!("codex-{}", args.name));
    validate_alias_name(&alias)?;

    let config = args
        .config
        .map(Ok)
        .unwrap_or_else(|| default_shell_config(shell))?;
    let block = alias_block(shell, &alias, &args.name);
    upsert_alias_block(&config, &alias, &block, args.force)?;

    println!(
        "installed {alias} for profile '{}' in {}",
        args.name,
        config.display()
    );
    println!("alias command:\n{block}");
    println!("{}", reload_hint(shell, &config));
    Ok(0)
}

fn uninstall_alias(args: UninstallAliasArgs) -> Result<u8, String> {
    let shell = resolve_shell(args.shell);
    if matches!(shell, EnvShell::Cmd) {
        return Err(
            "persistent cmd.exe aliases are not supported; use --shell powershell on Windows"
                .to_string(),
        );
    }

    let alias = args.alias.unwrap_or_else(|| format!("codex-{}", args.name));
    validate_alias_name(&alias)?;

    let config = args
        .config
        .map(Ok)
        .unwrap_or_else(|| default_shell_config(shell))?;
    remove_alias_block(&config, &alias)?;

    println!("removed {alias} from {}", config.display());
    println!("{}", reload_hint(shell, &config));
    Ok(0)
}

fn validate_alias_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));

    if valid {
        Ok(())
    } else {
        Err("alias name must contain only letters, numbers, '-' or '_'".to_string())
    }
}

fn alias_markers(alias: &str) -> (String, String) {
    (
        format!("# >>> codexswitch alias:{alias} >>>"),
        format!("# <<< codexswitch alias:{alias} <<<"),
    )
}

fn default_shell_config(shell: EnvShell) -> Result<PathBuf, String> {
    let home = home_dir()
        .ok_or_else(|| "could not determine home directory; pass --config".to_string())?;
    match shell {
        EnvShell::Bash | EnvShell::Auto => Ok(home.join(".bashrc")),
        EnvShell::Zsh => Ok(home.join(".zshrc")),
        EnvShell::Fish => Ok(home.join(".config").join("fish").join("config.fish")),
        EnvShell::PowerShell if cfg!(windows) => Ok(home
            .join("Documents")
            .join("PowerShell")
            .join("Microsoft.PowerShell_profile.ps1")),
        EnvShell::PowerShell => Ok(home
            .join(".config")
            .join("powershell")
            .join("Microsoft.PowerShell_profile.ps1")),
        EnvShell::Cmd => Err(
            "persistent cmd.exe aliases are not supported; use --shell powershell on Windows"
                .to_string(),
        ),
    }
}

fn alias_block(shell: EnvShell, alias: &str, profile: &str) -> String {
    let command = format!("codexswitch run {profile}");
    match shell {
        EnvShell::Bash | EnvShell::Zsh | EnvShell::Auto => {
            format!("alias {alias}={}", single_quote(&command))
        }
        EnvShell::Fish => format!("alias {alias} {}", single_quote(&command)),
        EnvShell::PowerShell => format!("function {alias} {{ codexswitch run {profile} @args }}"),
        EnvShell::Cmd => unreachable!("cmd aliases are rejected before rendering"),
    }
}

fn upsert_alias_block(
    config: &Path,
    alias: &str,
    block_body: &str,
    force: bool,
) -> Result<(), String> {
    let (start, end) = alias_markers(alias);
    let block = format!("{start}\n{block_body}\n{end}\n");
    let existing = match fs::read_to_string(config) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
        Err(err) => {
            return Err(format!(
                "failed to read shell config {}: {err}",
                config.display()
            ));
        }
    };

    let updated = if let Some(start_at) = existing.find(&start) {
        if !force {
            return Err(format!(
                "{alias} is already managed in {}; rerun with --force to replace it",
                config.display()
            ));
        }
        let after_start = start_at + start.len();
        let relative_end = existing[after_start..].find(&end).ok_or_else(|| {
            format!(
                "found start marker for {alias} in {} but no end marker",
                config.display()
            )
        })?;
        let end_at = after_start + relative_end + end.len();
        let mut next = String::new();
        next.push_str(&existing[..start_at]);
        next.push_str(&block);
        next.push_str(existing[end_at..].trim_start_matches('\n'));
        next
    } else {
        let mut next = existing;
        if !next.is_empty() && !next.ends_with('\n') {
            next.push('\n');
        }
        if !next.is_empty() {
            next.push('\n');
        }
        next.push_str(&block);
        next
    };

    if let Some(parent) = config.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create directory {}: {err}", parent.display()))?;
    }
    fs::write(config, updated)
        .map_err(|err| format!("failed to write shell config {}: {err}", config.display()))
}

fn remove_alias_block(config: &Path, alias: &str) -> Result<(), String> {
    let (start, end) = alias_markers(alias);
    let existing = fs::read_to_string(config)
        .map_err(|err| format!("failed to read shell config {}: {err}", config.display()))?;
    let updated = remove_marked_block(&existing, &start, &end).ok_or_else(|| {
        format!(
            "{alias} is not managed by codexswitch in {}",
            config.display()
        )
    })?;
    fs::write(config, updated)
        .map_err(|err| format!("failed to write shell config {}: {err}", config.display()))
}

fn remove_marked_block(existing: &str, start: &str, end: &str) -> Option<String> {
    let start_at = existing.find(start)?;
    let after_start = start_at + start.len();
    let relative_end = existing[after_start..].find(end)?;
    let mut end_at = after_start + relative_end + end.len();

    if existing[end_at..].starts_with("\r\n") {
        end_at += 2;
    } else if existing[end_at..].starts_with('\n') {
        end_at += 1;
    }

    let mut next = String::new();
    next.push_str(&existing[..start_at]);
    next.push_str(existing[end_at..].trim_start_matches('\n'));
    Some(next)
}

fn reload_hint(shell: EnvShell, config: &Path) -> String {
    match shell {
        EnvShell::Bash | EnvShell::Zsh | EnvShell::Auto => {
            format!("reload with: source {}", config.display())
        }
        EnvShell::Fish => format!("reload with: source {}", config.display()),
        EnvShell::PowerShell => format!(
            "reload with: . {}",
            powershell_quote(&config.to_string_lossy())
        ),
        EnvShell::Cmd => unreachable!("cmd aliases are rejected before rendering"),
    }
}

fn default_switch_home() -> Result<PathBuf, String> {
    home_dir()
        .map(|home| home.join(DEFAULT_SWITCH_DIR))
        .ok_or_else(|| "could not determine home directory; pass --root".to_string())
}

fn default_codex_home() -> Result<PathBuf, String> {
    if let Some(home) = env::var_os("CODEX_HOME") {
        Ok(PathBuf::from(home))
    } else {
        home_dir()
            .map(|home| home.join(DEFAULT_CODEX_DIR))
            .ok_or_else(|| "could not determine home directory; pass --from".to_string())
    }
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .or_else(|| {
            let drive = env::var_os("HOMEDRIVE")?;
            let path = env::var_os("HOMEPATH")?;
            let mut home = PathBuf::from(drive);
            home.push(path);
            Some(home)
        })
}

fn copy_non_account_config(source: &Path, destination: &Path, force: bool) -> Result<(), String> {
    if !source.is_dir() {
        return Err(format!(
            "source Codex home does not exist: {}",
            source.display()
        ));
    }
    fs::create_dir_all(destination).map_err(|err| {
        format!(
            "failed to create destination Codex home {}: {err}",
            destination.display()
        )
    })?;

    let entries = fs::read_dir(source).map_err(|err| {
        format!(
            "failed to read source Codex home {}: {err}",
            source.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("failed to read source entry: {err}"))?;
        let name = entry.file_name();
        let name_lossy = name.to_string_lossy();
        if is_account_entry(&name_lossy) {
            continue;
        }

        let from = entry.path();
        let to = destination.join(&name);
        copy_entry(&from, &to, force)?;
    }

    Ok(())
}

fn is_account_entry(name: &str) -> bool {
    ACCOUNT_FILES.contains(&name) || ACCOUNT_DIRS.contains(&name)
}

fn copy_entry(from: &Path, to: &Path, force: bool) -> Result<(), String> {
    let metadata = fs::symlink_metadata(from)
        .map_err(|err| format!("failed to read metadata for {}: {err}", from.display()))?;

    if metadata.file_type().is_symlink() {
        copy_symlink_target(from, to, force)
    } else if metadata.is_dir() {
        copy_dir(from, to, force)
    } else if metadata.is_file() {
        copy_file(from, to, force)
    } else {
        Ok(())
    }
}

fn copy_dir(from: &Path, to: &Path, force: bool) -> Result<(), String> {
    fs::create_dir_all(to)
        .map_err(|err| format!("failed to create directory {}: {err}", to.display()))?;
    let entries = fs::read_dir(from)
        .map_err(|err| format!("failed to read directory {}: {err}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("failed to read directory entry: {err}"))?;
        copy_entry(&entry.path(), &to.join(entry.file_name()), force)?;
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path, force: bool) -> Result<(), String> {
    if to.exists() && !force {
        return Err(format!(
            "{} already exists; rerun with --force to overwrite",
            to.display()
        ));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create directory {}: {err}", parent.display()))?;
    }
    fs::copy(from, to).map(|_| ()).map_err(|err| {
        format!(
            "failed to copy {} to {}: {err}",
            from.display(),
            to.display()
        )
    })
}

#[cfg(unix)]
fn copy_symlink_target(from: &Path, to: &Path, force: bool) -> Result<(), String> {
    use std::os::unix::fs as unix_fs;

    if to.exists() && !force {
        return Err(format!(
            "{} already exists; rerun with --force to overwrite",
            to.display()
        ));
    }
    if to.exists() {
        remove_existing(to)
            .map_err(|err| format!("failed to remove existing {}: {err}", to.display()))?;
    }
    let target = fs::read_link(from)
        .map_err(|err| format!("failed to read symlink {}: {err}", from.display()))?;
    unix_fs::symlink(target, to)
        .map_err(|err| format!("failed to create symlink {}: {err}", to.display()))
}

#[cfg(windows)]
fn copy_symlink_target(from: &Path, to: &Path, force: bool) -> Result<(), String> {
    let target = fs::read_link(from)
        .map_err(|err| format!("failed to read symlink {}: {err}", from.display()))?;
    let resolved = if target.is_absolute() {
        target
    } else {
        from.parent().unwrap_or_else(|| Path::new("")).join(target)
    };
    copy_entry(&resolved, to, force)
}

fn run_with_codex_home(profile_home: &Path, command: Vec<OsString>) -> Result<u8, String> {
    let mut parts = command.into_iter();
    let program = parts.next().unwrap_or_else(|| OsString::from("codex"));
    let status = Command::new(&program)
        .args(parts)
        .env("CODEX_HOME", profile_home)
        .env("CODEX_SQLITE_HOME", profile_home)
        .status()
        .map_err(|err| format!("failed to run {:?}: {err}", program))?;

    Ok(status.code().unwrap_or(1) as u8)
}

fn resolve_shell(shell: EnvShell) -> EnvShell {
    match shell {
        EnvShell::Auto if cfg!(windows) => EnvShell::PowerShell,
        EnvShell::Auto => EnvShell::Bash,
        other => other,
    }
}

fn env_command(shell: EnvShell, path: &Path) -> String {
    let value = path.to_string_lossy();
    match shell {
        EnvShell::Bash | EnvShell::Zsh | EnvShell::Auto => {
            format!("export CODEX_HOME={}", single_quote(&value))
        }
        EnvShell::Fish => format!("set -gx CODEX_HOME {}", single_quote(&value)),
        EnvShell::PowerShell => format!("$env:CODEX_HOME = {}", powershell_quote(&value)),
        EnvShell::Cmd => format!("set CODEX_HOME={value}"),
    }
}

fn single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn remove_existing(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_completion_shell_name_supports_common_shell_names() {
        assert_eq!(parse_completion_shell_name("bash"), Some(Shell::Bash));
        assert_eq!(parse_completion_shell_name("zsh"), Some(Shell::Zsh));
        assert_eq!(parse_completion_shell_name("fish"), Some(Shell::Fish));
        assert_eq!(parse_completion_shell_name("pwsh"), Some(Shell::PowerShell));
        assert_eq!(
            parse_completion_shell_name("powershell.exe"),
            Some(Shell::PowerShell)
        );
        assert_eq!(parse_completion_shell_name("elvish"), Some(Shell::Elvish));
    }

    #[test]
    fn parse_completion_shell_name_rejects_unknown_shells() {
        assert_eq!(parse_completion_shell_name("sh"), None);
        assert_eq!(parse_completion_shell_name("nu"), None);
        assert_eq!(parse_completion_shell_name(""), None);
    }

    #[test]
    fn remove_marked_block_removes_only_managed_alias_block() {
        let existing = "\
before
# >>> codexswitch alias:codex-work >>>
alias codex-work='codexswitch run work'
# <<< codexswitch alias:codex-work <<<
after
";

        let updated = remove_marked_block(
            existing,
            "# >>> codexswitch alias:codex-work >>>",
            "# <<< codexswitch alias:codex-work <<<",
        );

        assert_eq!(updated.as_deref(), Some("before\nafter\n"));
    }

    #[test]
    fn remove_marked_block_returns_none_without_matching_markers() {
        let updated = remove_marked_block(
            "alias codex-work='codexswitch run work'\n",
            "# >>> codexswitch alias:codex-work >>>",
            "# <<< codexswitch alias:codex-work <<<",
        );

        assert_eq!(updated, None);
    }

    #[test]
    fn alias_block_renders_shell_command_for_bash() {
        assert_eq!(
            alias_block(EnvShell::Bash, "codex-work", "work"),
            "alias codex-work='codexswitch run work'"
        );
    }
}
