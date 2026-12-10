from __future__ import annotations

import argparse
import json
import logging
from pathlib import Path

from .core import MDBListClient, ScrobbleQueue, SyncWorker
from .playerctl import PlayerMonitor


def _load_config(path: Path) -> dict:
    if not path.exists():
        raise FileNotFoundError(
            f"Config not found: {path}. Copy config.example.json and edit it."
        )
    return json.loads(path.read_text(encoding="utf-8"))


def main() -> None:
    parser = argparse.ArgumentParser(description="MDBList media player scrobbler")
    parser.add_argument(
        "--config",
        type=Path,
        default=Path.home() / ".config/mdblist-scrobbler/config.json",
    )
    parser.add_argument("--database", type=Path, default=Path.home() / ".local/share/mdblist-scrobbler/queue.sqlite3")
    parser.add_argument("--log-level", default="INFO")
    args = parser.parse_args()

    logging.basicConfig(
        level=getattr(logging, args.log_level.upper(), logging.INFO),
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )
    config = _load_config(args.config)
    api_key = config.get("api_key")
    if not api_key or api_key == "YOUR_MDBLIST_API_KEY":
        parser.error("Set api_key in your config file before starting.")

    args.database.parent.mkdir(parents=True, exist_ok=True)
    queue = ScrobbleQueue(args.database)
    client = MDBListClient(api_key=api_key)
    worker = SyncWorker(queue=queue, client=client)
    monitor = PlayerMonitor(queue=queue, poll_interval=float(config.get("poll_interval", 5)))

    logging.getLogger(__name__).info("Starting MDBList scrobbler")
    try:
        worker.start()
        monitor.run()
    except KeyboardInterrupt:
        logging.getLogger(__name__).info("Stopping")
    finally:
        monitor.stop()
        worker.stop()


if __name__ == "__main__":
    main()
