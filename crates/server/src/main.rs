use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

/// leiqvtt: self-hosted virtual tabletop server.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Address to listen on.
    #[arg(long, env = "LEIQVTT_BIND", default_value = leiqvtt_server::DEFAULT_BIND)]
    bind: SocketAddr,

    /// Directory for the SQLite database and uploaded assets.
    #[arg(
        long,
        env = "LEIQVTT_DATA_DIR",
        default_value = "./data",
        global = true
    )]
    data_dir: PathBuf,

    /// Without a command, the server runs.
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Manage the compendium: rules content imported from 5etools data.
    #[command(subcommand)]
    Compendium(CompendiumCommand),
}

#[derive(Debug, Subcommand)]
enum CompendiumCommand {
    /// Import a 5etools folder or a ZIP of it (monsters, spells, conditions for now).
    Import {
        /// The 5etools folder, its data/ folder, or a .zip of either.
        path: PathBuf,
        /// Import only this source code (for example MM or XPHB). Repeat for more.
        #[arg(long = "source", value_name = "CODE")]
        sources: Vec<String>,
        /// Print every warning, not just the first ones.
        #[arg(long)]
        verbose: bool,
    },
    /// List imported sources and their entry counts.
    List,
    /// Search imported entries by name and text.
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        limit: i64,
    },
    /// Remove an imported source and all of its entries.
    Remove {
        /// Source code, for example MM.
        source: String,
    },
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

    if let Some(Command::Compendium(command)) = cli.command {
        return compendium(&db, command).await;
    }

    let state =
        leiqvtt_server::AppState::new(db, &cli.data_dir).context("preparing the uploads folder")?;
    let app = leiqvtt_server::router(state);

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

/// Runs a `compendium` command and prints its result.
async fn compendium(db: &sqlx::SqlitePool, command: CompendiumCommand) -> anyhow::Result<()> {
    use leiqvtt_server::compendium::{files, store};

    match command {
        CompendiumCommand::Import {
            path,
            sources,
            verbose,
        } => {
            let started = std::time::Instant::now();
            let catalog = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
                let data =
                    files::open(&path).with_context(|| format!("opening {}", path.display()))?;
                leiqvtt_compendium::fivetools::load(data.as_ref()).context("reading 5etools data")
            })
            .await??;
            let read_in = started.elapsed();

            let summary = store::store(db, &catalog, &sources, |_| {})
                .await
                .context("storing the compendium")?;
            for wanted in &sources {
                if !summary
                    .sources
                    .iter()
                    .any(|(id, _)| id.eq_ignore_ascii_case(wanted))
                {
                    println!("warning: no entries for source {wanted}");
                }
            }
            println!(
                "imported {} entries from {} sources (read {:.1?}, stored {:.1?})",
                summary.entries(),
                summary.sources.len(),
                read_in,
                started.elapsed() - read_in
            );
            let shown = if verbose { catalog.warnings.len() } else { 10 };
            for warning in catalog.warnings.iter().take(shown) {
                let entry = warning
                    .entry
                    .as_deref()
                    .map(|e| format!(" [{e}]"))
                    .unwrap_or_default();
                println!(
                    "  skipped/warning: {}{entry}: {}",
                    warning.file, warning.message
                );
            }
            if catalog.warnings.len() > shown {
                println!(
                    "  … {} more warnings (use --verbose)",
                    catalog.warnings.len() - shown
                );
            }
        }
        CompendiumCommand::List => {
            for source in store::list_sources(db).await? {
                println!(
                    "{:<12} {:>5}  {}{}",
                    source.id,
                    source.entries,
                    source.name,
                    source.group.map(|g| format!(" ({g})")).unwrap_or_default()
                );
            }
        }
        CompendiumCommand::Search { query, limit } => {
            for hit in store::search(db, &query, limit).await? {
                println!("{:<10} {} ({})", hit.kind, hit.name, hit.source);
            }
        }
        CompendiumCommand::Remove { source } => {
            if store::remove_source(db, &source).await? {
                println!("removed {source}");
            } else {
                anyhow::bail!("no imported source {source}");
            }
        }
    }
    Ok(())
}
