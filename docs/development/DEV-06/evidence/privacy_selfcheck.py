"""Check output blocking with source fixture bytes; emits no fixture values."""
import json
from pathlib import Path
import tempfile
from privacy import fixture_patterns, persist_checked, PrivateOutputBlocked

patterns = fixture_patterns(Path(__file__).parent.parent / 'fixtures/secret_cases.json')
with tempfile.TemporaryDirectory() as directory:
    path = Path(directory) / 'output'
    persist_checked(path, b'{"safe":true}\n', patterns)
    path.unlink()
    for payload in (b'DEV06_S5_PRIVATE_TEST', b'x' * 32, b'\xff\xfe'):
        try:
            persist_checked(path, payload, patterns)
        except PrivateOutputBlocked:
            pass
        else:
            raise AssertionError('privacy guard did not reject fixture material')
        assert not path.exists(), 'private artifact persisted'
print(json.dumps({'safe_write':True,'blocked_writes':3,'private_bytes_emitted':False}))
