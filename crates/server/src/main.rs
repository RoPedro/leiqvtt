use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use tracing_subscriber::EnvFilter;

/// leiqvtt: self-hosted virtual tabletop server.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Address to listen on.
    #[arg(long, env = "LEIQVTT_BIND", default_value = leiqvtt_server::DEFAULT_BIND)]
    bind: SocketAddr,

    /// Directory for the SQLite database and uploaded assets.
    #[arg(long, env = "LEIQVTT_DATA_DIR", default_value = "./data")]
    data_dir: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("LEIQVTT_LOG")
                .unwrap_or_else(|_| EnvFilter::new("info,leiqvtt_server=debug")),
        )
        .init();

    let cli = Cli::parse();

    let db = leiqvtt_server::storage::open(&cli.data_dir)
        .await
        .context("opening database")?;
    let app = leiqvtt_server::router(leiqvtt_server::AppState { db });

    let listener = tokio::net::TcpListener::bind(cli.bind)
        .await
        .with_context(|| format!("binding {}", cli.bind))?;
    tracing::info!(
        "leiqvtt {} listening on http://{}",
        env!("CARGO_PKG_VERSION"),
        cli.bind
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    tracing::info!("shut down");
    Ok(())
}

async fn shutdown_signal() {
    if let Err(err) = tokio::signal::ctrl_c().await {
        tracing::error!("failed to listen for shutdown signal: {err}");
        std::future::pending::<()>().await;
    }
}
