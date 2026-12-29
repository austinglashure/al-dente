//! The `aldente` command-line binary.

mod commands;
mod output;

use clap::{Parser, Subcommand};

/// Al Dente: explore a repository's modules, functions and calls, indexed by Leña.
#[derive(Debug, Parser)]
#[command(
    name = "aldente",
    version,
    about,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Print the result as a JSON envelope (see `aldente schema envelope`).
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Option<Command>,

    /// Without a command: index a repository with Leña and open the GUI.
    #[command(flatten)]
    open: commands::serve::ServeArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Manage remote clones and indexes in the cache.
    Cache(commands::cache::CacheArgs),
    /// Check that git, Leña and the cache directory are usable.
    Doctor(commands::doctor::DoctorArgs),
    /// Print JSON Schemas for the envelope and data shapes.
    Schema(commands::schema::SchemaArgs),
    /// The same as `aldente [TARGET]`: index with Leña and open the GUI (127.0.0.1 only).
    Serve(commands::serve::ServeArgs),
}

/// Parses arguments, runs the command and exits with its exit code.
/// clap handles `--version` and `--help` itself.
///
/// Example: `aldente --version` prints `aldente 0.1.0` and exits 0.
fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        None => commands::serve::run(&cli.open, cli.json),
        Some(Command::Serve(args)) => commands::serve::run(args, cli.json),
        Some(Command::Cache(args)) => commands::cache::run(args, cli.json),
        Some(Command::Doctor(args)) => commands::doctor::run(args, cli.json),
        Some(Command::Schema(args)) => commands::schema::run(args, cli.json),
    };
    finish(result)
}

/// The process's exit code for a command's result; says what went wrong.
fn finish(result: anyhow::Result<aldente_model::ExitCode>) -> std::process::ExitCode {
    match result {
        Ok(code) => std::process::ExitCode::from(code.code()),
        // The reader closed early (e.g. `| head`); nothing more to say.
        Err(err) if output::is_broken_pipe(&err) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("aldente: internal error: {err:#}");
            std::process::ExitCode::from(aldente_model::ExitCode::Internal.code())
        }
    }
}
