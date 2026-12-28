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

    /// Admin account to create on start if there is none yet (the admin is the GM of every
    /// game). Ignored once an admin exists.
    #[arg(long, env = "LEIQVTT_ADMIN_USERNAME", global = true)]
    admin_username: Option<String>,

    /// Password for that admin account (at least 8 characters).
    #[arg(
        long,
        env = "LEIQVTT_ADMIN_PASSWORD",
        hide_env_values = true,
        global = true
    )]
    admin_password: Option<String>,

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

    ensure_admin(
        &db,
        cli.admin_username.as_deref(),
        cli.admin_password.as_deref(),
    )
    .await?;

    let state =
        leiqvtt_server::AppState::new(db, &cli.data_dir).context("preparing the uploads folder")?;
    // Images of deleted games, or of interrupted writes.
    match leiqvtt_server::assets::sweep_orphans(&state.db, &state.assets_dir).await {
        Ok(0) => {}
        Ok(n) => tracing::info!("deleted {n} image files no longer used by any game"),
        Err(error) => tracing::warn!("could not clean up image files: {error}"),
    }
    // Kept only so that deleting them could be undone.
    match leiqvtt_server::scenes::purge_deleted(&state.db).await {
        Ok(0) => {}
        Ok(n) => tracing::info!("removed {n} deleted scenes"),
        Err(error) => tracing::warn!("could not remove deleted scenes: {error}"),
    }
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

/// Creates the admin from the environment on first start.
async fn ensure_admin(
    db: &sqlx::SqlitePool,
    username: Option<&str>,
    password: Option<&str>,
) -> anyhow::Result<()> {
    use leiqvtt_server::accounts;
    match (username, password) {
        (Some(username), Some(password)) => {
            let created = accounts::ensure_admin(db, username, password)
                .await
                .context("creating the admin account from LEIQVTT_ADMIN_USERNAME/PASSWORD")?;
            if created {
                tracing::info!("created the admin account {username:?}");
            } else {
                tracing::info!(
                    "an admin account already exists: LEIQVTT_ADMIN_USERNAME/PASSWORD ignored"
                );
            }
        }
        _ => {
            if !accounts::admin_exists(db).await? {
                tracing::warn!(
                    "no admin account: set LEIQVTT_ADMIN_USERNAME and LEIQVTT_ADMIN_PASSWORD \
                     and restart to create one"
                );
            }
        }
    }
    Ok(())
}

/// Ctrl+C, or SIGTERM on Unix (what `docker stop` and systemd send).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!("failed to listen for Ctrl+C: {err}");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(err) => {
                tracing::error!("failed to listen for SIGTERM: {err}");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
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
                let found = summary
                    .sources
                    .iter()
                    .map(|(id, _)| id)
                    .chain(&summary.unchanged)
                    .any(|id| id.eq_ignore_ascii_case(wanted));
                if !found {
                    println!("warning: no entries for source {wanted}");
                }
            }
            println!(
                "imported {} entries from {} sources, {} sources unchanged (read {:.1?}, stored {:.1?})",
                summary.entries(),
                summary.sources.len(),
                summary.unchanged.len(),
                read_in,
                started.elapsed() - read_in
            );
            println!("  read: {}", catalog.kind_summary());
            println!("  files not imported: {}", catalog.skipped_summary());
            if verbose {
                for skipped in &catalog.skipped {
                    println!("    {} ({})", skipped.path, skipped.reason.as_str());
                }
            }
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
