use std::process::ExitCode;

use anyhow::Result;
use chrono::Local;
use clap::{Parser, Subcommand};
use orgsync_cli::client::Client;
use orgsync_cli::config::{self, Config, DEFAULT_ROOT};
use orgsync_cli::engine::{self, Report};
use orgsync_cli::state::{State, SyncBusy};

const EXIT_OFFLINE: u8 = 3;
const EXIT_BUSY: u8 = 4;

#[derive(Parser)]
#[command(
    name = "orgsync",
    version,
    about = "Sync org files with an orgsync server"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Init {
        #[arg(long)]
        server: String,
        #[arg(long)]
        token: String,
        #[arg(long, default_value = DEFAULT_ROOT)]
        root: String,
    },
    Sync {
        #[arg(short, long)]
        quiet: bool,
    },
    Agenda {
        #[arg(short, long, default_value_t = 7)]
        days: i64,
    },
    Status,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("orgsync: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let config_path = config::config_path();
    match cli.command {
        Command::Init {
            server,
            token,
            root,
        } => {
            let config = Config {
                server,
                token,
                root,
            };
            config.save(&config_path)?;
            std::fs::create_dir_all(config.root_dir())?;
            println!("saved {}", config_path.display());
        }
        Command::Sync { quiet } => {
            let config = Config::load(&config_path)?;
            let client = Client::new(&config.server, &config.token);
            let report = match engine::sync(&config.root_dir(), &config::state_path(), &client) {
                Ok(report) => report,
                Err(error) if error.is::<SyncBusy>() => {
                    eprintln!("orgsync: {error}");
                    return Ok(ExitCode::from(EXIT_BUSY));
                }
                Err(error) => return Err(error),
            };
            print_report(&report, quiet);
            if report.offline.is_some() {
                return Ok(ExitCode::from(EXIT_OFFLINE));
            }
        }
        Command::Agenda { days } => {
            let config = Config::load(&config_path)?;
            let today = Local::now().date_naive();
            print!(
                "{}",
                orgsync_cli::agenda::render_agenda(&config.root_dir(), today, days)?
            );
        }
        Command::Status => {
            let config = Config::load(&config_path)?;
            let state = State::load(&config::state_path())?;
            println!("server:    {}", config.server);
            println!("root:      {}", config.root_dir().display());
            println!("cursor:    {}", state.cursor);
            println!("documents: {}", state.documents.len());
            println!("headlines: {}", state.nodes.len());
            println!("pending:   {}", state.pending.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_report(report: &Report, quiet: bool) {
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if let Some(reason) = &report.offline {
        eprintln!("offline ({reason}); {} change(s) queued", report.pending);
    }
    if report.conflicts > 0 {
        eprintln!(
            "{} conflict(s): look for headlines tagged :CONFLICT:",
            report.conflicts
        );
    }
    if quiet {
        return;
    }
    for path in &report.written {
        println!("updated {path}");
    }
    for path in &report.removed {
        println!("removed {path}");
    }
    println!("pushed {}, pulled {}", report.pushed, report.pulled);
}
