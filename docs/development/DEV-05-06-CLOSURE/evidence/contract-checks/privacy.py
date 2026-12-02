"""Fail closed before persisting subprocess output; never echo blocked bytes."""
import json
import re

class EvidencePrivacyError(RuntimeError):
    pass

def fixture_values(*paths):
    values = set()
    for path in paths:
        for token in re.findall(rb'"(?:[^"\\]|\\.)*"', path.read_bytes()):
            try:
                value = json.loads(token).encode()
            except (ValueError, UnicodeError):
                continue
            if value.startswith(b"synthetic-"):
                values.add(value.rstrip(b"\n"))
    if len(values) < 2:
        raise EvidencePrivacyError("Fixture inventory unavailable; output capture denied")
    return tuple(values)

def check_output(streams, forbidden):
    if not forbidden or any(value and value in stream for stream in streams for value in forbidden):
        raise EvidencePrivacyError("Fixture content detected; output capture denied")
