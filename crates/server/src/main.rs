use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use orgsync_server::{Store, openapi_json, router, router_with_web};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "orgsync-server", version)]
struct Cli {
    #[arg(long, env = "ORGSYNC_DB", default_value = "orgsync.db", global = true)]
    db: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Serve {
        #[arg(long, env = "ORGSYNC_BIND", default_value = "127.0.0.1:7878")]
        bind: SocketAddr,
        #[arg(long, env = "ORGSYNC_WEB_DIR")]
        web_dir: Option<PathBuf>,
    },
    Openapi,
    Device {
        #[command(subcommand)]
        command: DeviceCommand,
    },
}

#[derive(Subcommand)]
enum DeviceCommand {
    Add { name: String },
    List,
    Revoke { id: String },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cli = Cli::parse();
    match cli.command {
        Command::Openapi => println!("{}", openapi_json()),
        Command::Serve { bind, web_dir } => {
            let store = open_store(&cli.db).await?;
            let app = match &web_dir {
                Some(dir) => router_with_web(store, dir),
                None => router(store),
            };
            let listener = tokio::net::TcpListener::bind(bind).await?;
            tracing::info!("listening on {bind}");
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
        Command::Device { command } => device(open_store(&cli.db).await?, command).await?,
    }
    Ok(())
}

async fn device(store: Store, command: DeviceCommand) -> anyhow::Result<()> {
    match command {
        DeviceCommand::Add { name } => {
            let (device, token) = store.add_device(&name).await?;
            println!("device: {}\ntoken:  {token}", device.id);
            println!("the token is shown only once");
        }
        DeviceCommand::List => {
            for device in store.list_devices().await? {
                let status = if device.revoked_at.is_some() {
                    "revoked"
                } else {
                    "active"
                };
                let seen = device.last_seen.as_deref().unwrap_or("never");
                println!(
                    "{}  {:<20} {status:<8} last seen {seen}",
                    device.id, device.name
                );
            }
        }
        DeviceCommand::Revoke { id } => {
            if !store.revoke_device(&id).await? {
                anyhow::bail!("no active device with id {id}");
            }
            println!("revoked {id}");
        }
    }
    Ok(())
}

async fn open_store(path: &str) -> anyhow::Result<Store> {
    Store::open(path)
        .await
        .with_context(|| format!("opening database {path}"))
}
