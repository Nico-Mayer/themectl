use std::process::ExitCode;

use clap::{ArgAction, CommandFactory, Parser, Subcommand};
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, filter::LevelFilter, fmt};

mod builtin;
mod cli;
mod core;
mod plugin;

use cli::theme::{App, AppearanceFilter, WallpaperCommand};

#[derive(Parser)]
#[command(version, about = "Apply one theme across your tools")]
struct Cli {
    /// Show more output; repeat for debug output
    #[arg(short, long, global = true, action = ArgAction::Count)]
    verbose: u8,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List themes
    #[command(visible_alias = "ls")]
    List {
        #[command(flatten)]
        filter: AppearanceFilter,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Apply a theme; `random` picks one, a picker opens without a theme
    Set {
        /// Theme id (family/variant) or `random`
        theme: Option<String>,
        #[command(flatten)]
        filter: AppearanceFilter,
    },
    /// Show the current theme
    Current {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Apply the current theme again
    Refresh,
    /// Choose the wallpaper of the current theme
    #[command(subcommand)]
    Wallpaper(WallpaperCommand),
    /// Show folders, settings and the status of every plugin
    Doctor {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Manage downloaded assets
    #[command(subcommand)]
    Cache(CacheCommand),
    /// Print a shell completion script
    Completions {
        /// Shell to generate completions for
        shell: clap_complete::Shell,
    },
    /// Install a theme or plugin from an https:// git url, or a local plugin folder
    Install {
        /// Git url or plugin folder
        source: String,
        /// Folder inside the repository that holds the plugin
        #[arg(long)]
        subdir: Option<String>,
        /// Name for a theme family (default: the repository name)
        #[arg(long)]
        name: Option<String>,
        /// Install a plugin without asking
        #[arg(long, short)]
        yes: bool,
    },
    /// Remove an installed theme or plugin
    #[command(visible_alias = "rm")]
    Uninstall {
        /// Theme family or plugin name
        name: String,
        /// Only look at themes
        #[arg(long, conflicts_with = "plugin")]
        theme: bool,
        /// Only look at plugins
        #[arg(long)]
        plugin: bool,
        /// Discard local changes in the clone without asking
        #[arg(long, short)]
        yes: bool,
    },
    /// Update installed themes and plugins to the newest commit
    Update {
        /// Only this theme or plugin
        name: Option<String>,
        /// Discard local changes in clones without asking
        #[arg(long, short)]
        yes: bool,
    },
    /// Install everything pinned in themectl.lock, for example on a new machine
    Sync {
        /// Discard local changes in clones without asking
        #[arg(long, short)]
        yes: bool,
    },
    /// Find themes and plugins on GitHub
    Search {
        /// Words to search for
        query: Option<String>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Work with plugins
    #[command(subcommand)]
    Plugin(cli::plugin::PluginCommand),
    /// Apply the theme of the current schedule slot; the schedule job runs this
    Auto,
    /// Switch between light and dark themes by time of day
    #[command(subcommand)]
    Schedule(cli::schedule::ScheduleCommand),
}

#[derive(Subcommand)]
enum CacheCommand {
    /// Delete downloaded assets
    Clear,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let auto = matches!(cli.command, Command::Auto);
    init_logging(cli.verbose, auto);
    match run(cli) {
        Ok(code) => code,
        Err(err) if auto => {
            tracing::error!("{err:#}");
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("Error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    let verbose = cli.verbose > 0;
    match cli.command {
        Command::List { filter, json } => cli::theme::list(&App::load(verbose)?, &filter, json),
        Command::Set { theme, filter } => cli::theme::set(&App::load(verbose)?, theme, &filter),
        Command::Current { json } => cli::theme::current(&App::load(verbose)?, json),
        Command::Refresh => cli::theme::refresh(&App::load(verbose)?),
        Command::Wallpaper(command) => cli::theme::wallpaper(&App::load(verbose)?, command),
        Command::Doctor { json } => cli::doctor::doctor(json),
        Command::Cache(CacheCommand::Clear) => {
            let dirs = core::dirs::Dirs::detect()?;
            if dirs.clear_cache()? {
                println!("Deleted downloaded assets in {}.", dirs.assets().display());
            } else {
                println!("No downloaded assets to delete.");
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Completions { shell } => {
            clap_complete::generate(
                shell,
                &mut Cli::command(),
                "themectl",
                &mut std::io::stdout(),
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Install {
            source,
            subdir,
            name,
            yes,
        } => cli::install::install(&source, subdir.as_deref(), name.as_deref(), yes),
        Command::Uninstall {
            name,
            theme,
            plugin,
            yes,
        } => {
            let kind = match (theme, plugin) {
                (true, _) => Some(core::lock::Kind::Theme),
                (_, true) => Some(core::lock::Kind::Plugin),
                _ => None,
            };
            cli::install::uninstall(&name, kind, yes)
        }
        Command::Update { name, yes } => cli::install::update(name.as_deref(), yes),
        Command::Sync { yes } => cli::install::sync(yes),
        Command::Search { query, json } => cli::search::search(query, json),
        Command::Plugin(cmd) => cli::plugin::run(cmd),
        Command::Auto => cli::schedule::auto(verbose),
        Command::Schedule(cmd) => cli::schedule::run(cmd),
    }
}

struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, w: &mut fmt::format::Writer<'_>) -> std::fmt::Result {
        write!(
            w,
            "{}",
            jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S")
        )
    }
}

/// Logs to stderr; `auto` also appends to `auto.log`, because nobody sees
/// its stderr when the schedule job runs it.
fn init_logging(verbose: u8, auto: bool) {
    let level = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    let filter = EnvFilter::try_from_env("THEMECTL_LOG").unwrap_or_else(|_| EnvFilter::new(level));
    let stderr = fmt::layer()
        .with_writer(|| cli::feedback::LogWriter)
        .with_target(false)
        .without_time()
        .with_filter(filter);
    let file = auto
        .then(cli::schedule::log_writer)
        .flatten()
        .map(|writer| {
            fmt::layer()
                .with_writer(writer)
                .with_ansi(false)
                .with_target(false)
                .with_timer(LocalTime)
                .with_filter(LevelFilter::INFO)
        });
    tracing_subscriber::registry()
        .with(stderr)
        .with(file)
        .init();
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALIASES: &[(&str, &str)] = &[("list", "ls"), ("uninstall", "rm")];

    const SHORT_FLAGS: &[(&str, char)] = &[
        ("verbose", 'v'),
        ("yes", 'y'),
        ("help", 'h'),
        ("version", 'V'),
    ];

    /// Commands that change something, plus `completions`. Every other
    /// command only reads and must have `--json`.
    const NO_JSON: &[&str] = &[
        "set",
        "refresh",
        "wallpaper set",
        "cache clear",
        "completions",
        "install",
        "uninstall",
        "update",
        "sync",
        "auto",
        "schedule enable",
        "schedule disable",
    ];

    fn visit(cmd: &clap::Command, path: &str, leaves: &mut Vec<(String, bool)>) {
        let shown = if path.is_empty() { "themectl" } else { path };
        let expected: Vec<&str> = ALIASES
            .iter()
            .filter(|(name, _)| *name == cmd.get_name())
            .map(|(_, alias)| *alias)
            .collect();
        assert_eq!(
            cmd.get_all_aliases().collect::<Vec<_>>(),
            expected,
            "aliases of `{shown}`"
        );
        assert_eq!(
            cmd.get_visible_aliases().collect::<Vec<_>>(),
            expected,
            "visible aliases of `{shown}`"
        );
        for arg in cmd.get_arguments() {
            assert!(
                arg.get_all_short_aliases().is_none_or(|a| a.is_empty()),
                "`{shown}` has a short alias on --{}",
                arg.get_long().unwrap_or_default()
            );
            if let Some(short) = arg.get_short() {
                assert!(
                    arg.get_long()
                        .is_some_and(|long| SHORT_FLAGS.contains(&(long, short))),
                    "`{shown}` has the short flag -{short}, which is not in the table"
                );
            }
        }
        let subcommands: Vec<_> = cmd
            .get_subcommands()
            .filter(|sub| sub.get_name() != "help")
            .collect();
        if subcommands.is_empty() {
            let json = cmd
                .get_arguments()
                .any(|arg| arg.get_long() == Some("json"));
            leaves.push((path.to_string(), json));
            return;
        }
        assert!(
            cmd.is_subcommand_required_set() && cmd.is_arg_required_else_help_set(),
            "`{shown}` must print help when run without a subcommand"
        );
        for sub in subcommands {
            let path = format!("{path} {}", sub.get_name());
            visit(sub, path.trim_start(), leaves);
        }
    }

    #[test]
    fn surface_follows_the_conventions() {
        let mut cmd = Cli::command();
        cmd.build();
        cmd.clone().debug_assert();
        let mut leaves = Vec::new();
        visit(&cmd, "", &mut leaves);
        for (path, json) in &leaves {
            assert!(
                *json || NO_JSON.contains(&path.as_str()),
                "`{path}` needs --json, or a place in NO_JSON when it changes something"
            );
        }
        for path in NO_JSON {
            assert!(
                leaves.iter().any(|(leaf, _)| leaf == path),
                "NO_JSON names `{path}`, which is not a command"
            );
        }
    }
}
