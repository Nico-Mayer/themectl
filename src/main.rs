use std::process::ExitCode;

use clap::{ArgAction, CommandFactory, Parser, Subcommand};
use tracing_subscriber::EnvFilter;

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
    #[command(visible_aliases = ["use", "apply"])]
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
    Wallpaper {
        #[command(subcommand)]
        command: Option<WallpaperCommand>,
    },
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
    /// Work with plugins
    #[command(subcommand)]
    Plugin(cli::plugin::PluginCommand),
}

#[derive(Subcommand)]
enum CacheCommand {
    /// Delete downloaded assets
    Clear,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logging(cli.verbose);
    match run(cli) {
        Ok(code) => code,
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
        Command::Wallpaper { command } => cli::theme::wallpaper(&App::load(verbose)?, command),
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
        Command::Plugin(cmd) => cli::plugin::run(cmd),
    }
}

fn init_logging(verbose: u8) {
    let level = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    let filter = EnvFilter::try_from_env("THEMECTL_LOG").unwrap_or_else(|_| EnvFilter::new(level));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .without_time()
        .init();
}
