# MDBList Player Scrobbler

Linux MDBList media scrobbler for VLC and MPV with playback tracking and offline queue.

> **Status: experimental / alpha.** The initial implementation is a prototype. Validate MDBList API behavior with a real account and test VLC/MPV MPRIS integration on your system before relying on it.

## Features

- Detects media playback through MPRIS using `playerctl`.
- Supports VLC and MPV when their MPRIS interfaces are available.
- Parses media titles from common filenames.
- Stores pending scrobbles in a local SQLite queue for retry after network interruptions.
- Includes a command-line entry point and a user systemd service template.

## Requirements

- Linux desktop with an MPRIS-capable media player.
- `playerctl` available on `PATH`.
- Python 3.10 or newer.
- An MDBList API key/token configured locally.

For MPV, install and enable an MPRIS integration such as `mpv-mpris`. VLC must expose its MPRIS interface on your desktop.

## Install

```bash
python -m venv .venv
. .venv/bin/activate
pip install .
```

Copy `config.example.json` to the application's configuration location and fill in your MDBList credentials. Keep credentials out of version control.

## Run

```bash
mdblist-scrobbler --help
```

See the CLI help for the available initialization and run commands. The service template is in `systemd/mdblist-scrobbler.service`; review and adjust its paths and environment before installing it as a user service.

## Development

```bash
pip install -e '.[dev]'
pytest
```

## Limitations and validation needed

This is an early prototype, not a verified production scrobbler. The MDBList endpoint and request/response assumptions must be checked against current official API documentation and a real account. Player metadata, pause/seek behavior, duplicate prevention, queue recovery, and VLC/MPV behavior need end-to-end testing. Contributions and bug reports are welcome.

## License

No license has been selected yet. All rights are reserved unless and until a license is added by the repository owner.
