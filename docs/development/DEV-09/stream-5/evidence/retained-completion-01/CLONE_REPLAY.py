import sys;sys.dont_write_bytecode=True
import json
from pathlib import Path
repo=Path('/workspace/s5-dev09-completion-carrier');execution=Path('/workspace/s5-dev09-c2');root=Path('/tmp/dev09-completion-delivery')
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'));import dev09_completion as c
assert str(Path(c.__file__).resolve()).startswith(str(repo))
app=c.applicability(execution,repo,repo);receipt=c.trace_check((root/'complete.execve.txt').read_bytes(),execution)
assert receipt['historical_paths_relabelled']is False
print(json.dumps(dict(status='ACTUAL_TRACE_OTHER_CHECKOUT_METADATA_REPLAY_VERIFIED',verifier_source=c.head(repo),verifier_tree=c.tree(repo,c.head(repo)),actual_import_path=c.__file__,original_recorded_verifier_argument=receipt['recorded_verifier_argument'],trace=receipt,applicability=app,scope='actual completed trace and Git applicability only; semantic corpus independently checked by complete/seal/collect',product_test_bodies_executed=False),indent=2))
