"""Block known synthetic secret material before persisting child output.

This guard supplements predicate-only assertions; it cannot establish that an
arbitrary diagnostic is free of transformed or previously unknown secrets.
"""
import json
from pathlib import Path


class PrivateOutputBlocked(Exception):
    def __str__(self):
        return "PRIVATE_OUTPUT_BLOCKED"


def fixture_patterns(path: Path):
    patterns = {b"DEV06_S5_PRIVATE_"}
    for row in json.loads(path.read_bytes()):
        if "body_utf8" in row:
            raw = row["body_utf8"].encode()
        elif "body_hex" in row:
            raw = bytes.fromhex(row["body_hex"])
        elif "repeat_byte" in row:
            raw = bytes([row["repeat_byte"]]) * row["bytes"]
        else:
            continue
        for value in (raw, raw[:-1] if raw.endswith(b"\n") else raw):
            if not value:
                continue
            patterns.add(value)
            if len(value) >= 32:
                patterns.add(value[:32])
    return patterns


def inspect(data: bytes, patterns):
    if any(pattern and pattern in data for pattern in patterns):
        raise PrivateOutputBlocked()


def persist_checked(path: Path, data: bytes, patterns):
    inspect(data, patterns)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
