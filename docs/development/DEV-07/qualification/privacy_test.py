"""Meaningful leakage refusal checks without real credentials or DB execution."""
import tempfile
from pathlib import Path
from privacy import Guard,PrivateOutputBlocked
with tempfile.TemporaryDirectory()as folder:
 g=Guard();g.register('test-only-guard-marker /+')
 for data in [b'test-only-guard-marker /+',b'test-only-guard-marker%20%2F%2B',b'postgresql://hidden',b'-----BEGIN PRIVATE KEY-----']:
  path=Path(folder)/'must-not-exist'
  try:g.persist(path,data)
  except PrivateOutputBlocked:pass
  else:raise AssertionError('private output accepted')
  assert not path.exists()
 g.persist(Path(folder)/'safe',b'SAFE_CODE\n')
 assert(Path(folder)/'safe').read_bytes()==b'SAFE_CODE\n'
print('PRIVACY_REFUSAL_BEFORE_PERSISTENCE_PASS')
