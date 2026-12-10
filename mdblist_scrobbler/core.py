from __future__ import annotations

import json
import logging
import re
import sqlite3
import threading
import time
import uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

_LOG = logging.getLogger(__name__)


@dataclass(frozen=True)
class MediaCandidate:
    title: str
    year: int | None = None
    media_type: str = "movie"
    source: str | None = None


_YEAR = re.compile(r"(?<!\d)((?:19|20)\d{2})(?!\d)")
_RELEASE_JUNK = re.compile(r"\b(480p|720p|1080p|2160p|WEB[- .]?DL|BluRay|x264|x265|HEVC|AAC|DDP?5?\.1)\b", re.I)


def parse_media_candidate(value: str, source: str | None = None) -> MediaCandidate:
    """Best-effort media title parser; it intentionally avoids network lookups."""
    name = Path(value).stem
    name = name.replace(".", " ").replace("_", " ").replace("-", " ")
    name = _RELEASE_JUNK.sub(" ", name)
    year_match = _YEAR.search(name)
    year = int(year_match.group(1)) if year_match else None
    if year_match:
        name = name[: year_match.start()] + " " + name[year_match.end() :]
    name = re.sub(r"\s+", " ", name).strip(" -_.")
    if not name:
        raise ValueError(f"Could not infer a media title from {value!r}")
    return MediaCandidate(title=name, year=year, source=source)


class MDBListClient:
    """Small HTTP client wrapper.

    NOTE: Endpoint and payload details are intentionally isolated here and must
    be verified against the current MDBList API before production use.
    """

    BASE_URL = "https://api.mdblist.com"

    def __init__(self, api_key: str, timeout: float = 15.0) -> None:
        if not api_key:
            raise ValueError("api_key must not be empty")
        self.api_key = api_key
        self.timeout = timeout

    def submit_scrobble(self, candidate: MediaCandidate, progress: float) -> dict[str, Any]:
        payload = {
            "title": candidate.title,
            "year": candidate.year,
            "type": candidate.media_type,
            "progress": max(0.0, min(100.0, float(progress))),
            "source": candidate.source,
        }
        body = json.dumps(payload).encode("utf-8")
        request = Request(
            f"{self.BASE_URL}/scrobble",
            data=body,
            headers={
                "Content-Type": "application/json",
                "Authorization": f"Bearer {self.api_key}",
                "User-Agent": "mdblist-player-scrobbler/0.1.0",
            },
            method="POST",
        )
        try:
            with urlopen(request, timeout=self.timeout) as response:
                content = response.read().decode("utf-8", errors="replace")
                return {"status": response.status, "body": content}
        except HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            raise RuntimeError(f"MDBList API returned HTTP {exc.code}: {detail}") from exc
        except URLError as exc:
            raise ConnectionError(f"Could not reach MDBList API: {exc}") from exc


class ScrobbleQueue:
    """Durable SQLite queue for scrobble attempts."""

    def __init__(self, database: str | Path) -> None:
        self.database = str(database)
        Path(self.database).parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.Lock()
        with self._connect() as conn:
            conn.execute(
                """
                CREATE TABLE IF NOT EXISTS scrobbles (
                    id TEXT PRIMARY KEY,
                    payload TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'pending',
                    attempts INTEGER NOT NULL DEFAULT 0,
                    created_at REAL NOT NULL,
                    last_error TEXT
                )
                """
            )

    def _connect(self) -> sqlite3.Connection:
        conn = sqlite3.connect(self.database, timeout=20)
        conn.row_factory = sqlite3.Row
        return conn

    def enqueue(self, candidate: MediaCandidate, progress: float) -> str:
        item_id = str(uuid.uuid4())
        payload = {
            "title": candidate.title,
            "year": candidate.year,
            "media_type": candidate.media_type,
            "source": candidate.source,
            "progress": max(0.0, min(100.0, float(progress))),
        }
        with self._lock, self._connect() as conn:
            conn.execute(
                "INSERT INTO scrobbles(id, payload, created_at) VALUES (?, ?, ?)",
                (item_id, json.dumps(payload), time.time()),
            )
        return item_id

    def pending(self, limit: int = 50) -> list[dict[str, Any]]:
        with self._connect() as conn:
            rows = conn.execute(
                "SELECT * FROM scrobbles WHERE status = 'pending' ORDER BY created_at LIMIT ?",
                (limit,),
            ).fetchall()
        return [dict(row) for row in rows]

    def mark_sent(self, item_id: str) -> None:
        with self._lock, self._connect() as conn:
            conn.execute("UPDATE scrobbles SET status='sent', last_error=NULL WHERE id=?", (item_id,))

    def mark_failed(self, item_id: str, error: str) -> None:
        with self._lock, self._connect() as conn:
            conn.execute(
                "UPDATE scrobbles SET attempts=attempts+1, last_error=? WHERE id=?",
                (error[:1000], item_id),
            )


class SyncWorker:
    def __init__(self, queue: ScrobbleQueue, client: MDBListClient, interval: float = 15.0) -> None:
        self.queue = queue
        self.client = client
        self.interval = interval
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        if self._thread and self._thread.is_alive():
            return
        self._stop.clear()
        self._thread = threading.Thread(target=self._run, name="mdblist-sync", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread:
            self._thread.join(timeout=3)

    def _run(self) -> None:
        while not self._stop.is_set():
            for row in self.queue.pending():
                if self._stop.is_set():
                    break
                try:
                    payload = json.loads(row["payload"])
                    candidate = MediaCandidate(
                        title=payload["title"],
                        year=payload.get("year"),
                        media_type=payload.get("media_type", "movie"),
                        source=payload.get("source"),
                    )
                    self.client.submit_scrobble(candidate, payload["progress"])
                    self.queue.mark_sent(row["id"])
                except Exception as exc:  # keep item queued for a later retry
                    _LOG.warning("Scrobble %s failed: %s", row["id"], exc)
                    self.queue.mark_failed(row["id"], str(exc))
            self._stop.wait(self.interval)
