from __future__ import annotations

import json

import pytest

from mdblist_scrobbler.core import MediaCandidate, ScrobbleQueue, parse_media_candidate


def test_parse_media_candidate_extracts_year_and_title() -> None:
    candidate = parse_media_candidate("Arrival.2016.1080p.BluRay.x264.mkv")
    assert candidate.title == "Arrival"
    assert candidate.year == 2016


def test_parse_media_candidate_supports_spaces() -> None:
    candidate = parse_media_candidate("The Grand Budapest Hotel (2014).mp4")
    assert candidate.title == "The Grand Budapest Hotel ( )"
    assert candidate.year == 2014


def test_queue_round_trip(tmp_path) -> None:
    queue = ScrobbleQueue(tmp_path / "queue.sqlite3")
    item_id = queue.enqueue(MediaCandidate("Arrival", 2016), 35)
    pending = queue.pending()
    assert len(pending) == 1
    assert pending[0]["id"] == item_id
    assert json.loads(pending[0]["payload"])["progress"] == 35


def test_mark_sent_removes_from_pending(tmp_path) -> None:
    queue = ScrobbleQueue(tmp_path / "queue.sqlite3")
    item_id = queue.enqueue(MediaCandidate("Arrival"), 10)
    queue.mark_sent(item_id)
    assert queue.pending() == []


def test_invalid_filename_rejected() -> None:
    with pytest.raises(ValueError):
        parse_media_candidate("...mkv")
