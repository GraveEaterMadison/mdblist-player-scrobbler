use anyhow::{Context, Result};
use mpris::{PlaybackStatus, PlayerFinder};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    thread,
    time::{Duration, Instant},
};
use tracing::{debug, info, warn};

use crate::{queue::{QueuedScrobble, ScrobbleQueue}, title::{clean_title, MediaItem}};

pub fn monitor(
    queue: &mut ScrobbleQueue,
    poll_interval: Duration,
    queue_interval: Duration,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    let finder = PlayerFinder::new().context("Connecting to the session D-Bus for MPRIS")?;
    let mut last_queued: HashMap<String, Instant> = HashMap::new();
    info!("MPRIS monitor started; waiting for players");

    while !stop.load(Ordering::SeqCst) {
        match finder.find_all() {
            Ok(players) => {
                for player in players {
                    let identity = player.identity().to_string();
                    let status = match player.get_playback_status() {
                        Ok(value) => value,
                        Err(error) => { debug!(player=%identity, %error, "Could not read player status"); continue; }
                    };
                    if status != PlaybackStatus::Playing { continue; }

                    let metadata = match player.get_metadata() {
                        Ok(value) => value,
                        Err(error) => { debug!(player=%identity, %error, "Could not read metadata"); continue; }
                    };
                    let Some(raw_title) = metadata.title() else { continue; };
                    let (title, year) = clean_title(raw_title);
                    if title.is_empty() { continue; }
                    let position = player.get_position().unwrap_or_default().as_secs_f64();
                    let duration = metadata.length().map(|d| d.as_secs_f64());
                    let progress = duration
                        .filter(|d| *d > 0.0)
                        .map(|d| (position / d * 100.0).clamp(0.0, 100.0))
                        .unwrap_or(0.0);
                    let track_id = metadata.track_id().map(|id| id.to_string());
                    let key = format!("{}:{}", identity, track_id.as_deref().unwrap_or(&title));
                    let should_queue = last_queued.get(&key)
                        .map(|at| at.elapsed() >= queue_interval)
                        .unwrap_or(true);
                    if !should_queue { continue; }

                    let media = MediaItem {
                        title,
                        year,
                        media_type: "movie".into(),
                        player: identity.clone(),
                        track_id,
                    };
                    queue.enqueue(QueuedScrobble {
                        id: String::new(),
                        media,
                        progress_percent: progress,
                        duration_seconds: duration,
                        position_seconds: position,
                    })?;
                    last_queued.insert(key, Instant::now());
                    info!(player=%identity, progress_percent=progress, "Queued playback checkpoint");
                }
            }
            Err(error) => warn!(%error, "Could not enumerate MPRIS players"),
        }
        for _ in 0..poll_interval.as_secs().max(1) {
            if stop.load(Ordering::SeqCst) { break; }
            thread::sleep(Duration::from_secs(1));
        }
    }
    Ok(())
}
