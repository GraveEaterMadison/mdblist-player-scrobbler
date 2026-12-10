from __future__ import annotations

import json
import logging
import subprocess
import time
from pathlib import Path

from .core import MediaCandidate, ScrobbleQueue, parse_media_candidate

_LOG = logging.getLogger(__name__)


class PlayerMonitor:
    """Poll MPRIS players through playerctl and queue playback updates."""

    def __init__(self, queue: ScrobbleQueue, poll_interval: float = 5.0) -> None:
        self.queue = queue
        self.poll_interval = max(1.0, poll_interval)
        self._stop = False
        self._last_position: dict[str, int] = {}

    @staticmethod
    def _playerctl(*args: str) -> str:
        result = subprocess.run(
            ["playerctl", *args],
            check=True,
            capture_output=True,
            text=True,
            timeout=4,
        )
        return result.stdout.strip()

    def _players(self) -> list[str]:
        try:
            value = self._playerctl("-l")
            return [player for player in value.splitlines() if player]
        except (FileNotFoundError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
            return []

    def _metadata(self, player: str) -> dict[str, str]:
        output = self._playerctl("-p", player, "metadata", "--format", "{{title}}\t{{artist}}\t{{length}}\t{{mpris:length}}\t{{mpris:trackid}}")
        parts = output.split("\t")
        keys = ["title", "artist", "length", "mpris_length", "track_id"]
        return {key: parts[index] if index < len(parts) else "" for index, key in enumerate(keys)}

    def _status(self, player: str) -> str:
        try:
            return self._playerctl("-p", player, "status").lower()
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            return "stopped"

    def _position(self, player: str) -> int:
        try:
            return int(self._playerctl("-p", player, "position"))
        except (ValueError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
            return 0

    def _candidate(self, player: str, metadata: dict[str, str]) -> MediaCandidate | None:
        title = metadata.get("title", "").strip()
        if not title:
            return None
        source = player.split(".")[0]
        return parse_media_candidate(title, source=source)

    def run(self) -> None:
        while not self._stop:
            for player in self._players():
                if self._status(player) != "playing":
                    continue
                metadata = self._metadata(player)
                candidate = self._candidate(player, metadata)
                if not candidate:
                    continue
                position = self._position(player)
                length = int(metadata.get("mpris_length") or metadata.get("length") or 0)
                progress = (position / length * 100.0) if length > 0 else 0.0
                track_id = metadata.get("track_id") or candidate.title
                previous = self._last_position.get(player)
                # Queue at coarse intervals, rather than every polling tick.
                if previous is None or position - previous >= 60:
                    self.queue.enqueue(candidate, progress)
                    self._last_position[player] = position
            time.sleep(self.poll_interval)

    def stop(self) -> None:
        self._stop = True
