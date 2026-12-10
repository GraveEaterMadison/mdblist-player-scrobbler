use anyhow::{Context, Result};
use clap::Parser;
use std::{
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    thread,
    time::Duration,
};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use mdblist_scrobbler::{
    api::ApiClient,
    config::{default_config_path, default_database_path, Config},
    player,
    queue::ScrobbleQueue,
};

#[derive(Debug, Parser)]
#[command(name = "mdblist-scrobbler", version, about = "Native Rust MPRIS playback monitor with a durable local queue")]
struct Args {
    #[arg(long, default_value_os_t = default_config_path())]
    config: PathBuf,
    #[arg(long, default_value_os_t = default_database_path())]
    database: PathBuf,
    #[arg(long)]
    check_config: bool,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();
    let args = Args::parse();
    let config = Config::load(&args.config)?;
    if args.check_config {
        info!(path=%args.config.display(), "Configuration is valid");
        return Ok(());
    }

    let api = ApiClient::new(&config)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_handler = Arc::clone(&stop);
    ctrlc::set_handler(move || stop_handler.store(true, Ordering::SeqCst))
        .context("Installing Ctrl-C handler")?;

    let sync_stop = Arc::clone(&stop);
    let sync_interval = Duration::from_secs(15);
    let sync_enabled = api.is_enabled();
    let database_for_sync = args.database.clone();
    let sync_thread = thread::spawn(move || {
        if !sync_enabled {
            info!("Remote sync disabled; checkpoints will remain in the local SQLite queue");
            return;
        }
        let mut queue = match ScrobbleQueue::open(&database_for_sync) {
            Ok(queue) => queue,
            Err(error) => { warn!(%error, "Could not open sync queue"); return; }
        };
        while !sync_stop.load(Ordering::SeqCst) {
            match queue.pending(40) {
                Ok(items) => for item in items {
                    match api.submit(&item) {
                        Ok(()) => {
                            if let Err(error) = queue.mark_sent(&item.id) {
                                warn!(%error, "Could not mark event sent");
                            }
                        }
                        Err(error) => {
                            let _ = queue.mark_failed(&item.id, &error.to_string());
                            warn!(%error, "Sync attempt failed; event remains queued");
                        }
                    }
                },
                Err(error) => warn!(%error, "Could not read pending queue"),
            }
            thread::sleep(sync_interval);
        }
    });

    info!("Starting native Rust MDBList player monitor");
    let mut monitor_queue = ScrobbleQueue::open(&args.database)?;
    let monitor_result = player::monitor(
        &mut monitor_queue,
        config.poll_interval(),
        Duration::from_secs(config.queue_interval_seconds),
        Arc::clone(&stop),
    );
    stop.store(true, Ordering::SeqCst);
    let _ = sync_thread.join();
    monitor_result
}
