# MDBList Player Scrobbler

Native Rust Linux playback monitor for MPRIS-capable media players, with a durable SQLite event queue.

> **Status: alpha / experimental.** The Rust player-monitoring and local queue are implemented as a native Rust foundation. MDBList's current public API has not yet been verified to expose a playback-scrobbling endpoint. Remote sync is therefore disabled by default; playback checkpoints are retained locally.

## Why Rust

- Native compiled executable; no Python runtime.
- Direct MPRIS/D-Bus discovery through the Rust `mpris` crate; no `playerctl` subprocess polling.
- SQLite WAL-backed local queue.
- Configurable polling and checkpoint intervals.
- systemd user-service template.

## Supported players

Any player exposing MPRIS on the user's session D-Bus can be discovered. For MPV, install an MPRIS bridge such as `mpv-mpris`. VLC must have its MPRIS interface enabled. Player discovery is capability-based; it is not yet a guarantee that every VLC/MPV package exposes all metadata consistently.

## Build

Install Rust stable and the system D-Bus runtime/development components required by your distribution, then:

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

The executable is `target/release/mdblist-scrobbler`.

## Configure

Create `~/.config/mdblist-scrobbler/config.toml`:

```toml
api_key = "YOUR_MDBLIST_API_KEY"
api_url = "https://api.mdblist.com"
poll_interval_seconds = 5
queue_interval_seconds = 60
api_enabled = false
```

Keep the real key only in this local file. Do not commit it.

Validate configuration:

```bash
mdblist-scrobbler --check-config
```

The SQLite queue is stored under the user's local data directory at `mdblist-scrobbler/queue.sqlite3` by default.

## Remote API status

The `ApiClient` isolates the remote transport, but `/scrobble` and Bearer-token authentication are provisional assumptions from the original prototype, **not verified MDBList API behavior**. `api_enabled` defaults to `false`. Do not enable it until official MDBList documentation or an API maintainer confirms the endpoint, authentication, request schema, and idempotency behavior. Until then the app can monitor MPRIS and retain checkpoints in SQLite without sending unverified requests.

## systemd user service

After installing the binary to `~/.local/bin/mdblist-scrobbler`, copy `systemd/mdblist-scrobbler.service` to `~/.config/systemd/user/`, then:

```bash
systemctl --user daemon-reload
systemctl --user enable --now mdblist-scrobbler.service
journalctl --user -u mdblist-scrobbler.service -f
```

## Roadmap

- Confirm MDBList playback/scrobble API support and implement the official contract.
- Add reliable track/session transition handling and deduplication across restarts.
- Add explicit movie/episode identification and metadata matching.
- Add retry backoff, queue inspection, and safe queue pruning.
- Test real VLC and MPV sessions across pause, seek, resume, and player restart.
- Package for Arch Linux (PKGBUILD) and other distributions.
