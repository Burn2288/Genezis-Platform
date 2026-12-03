import sys;sys.dont_write_bytecode=True
import json,subprocess,traceback
from pathlib import Path
repo=Path('/workspace/s5-dev09-c2');sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
import dev09_collect
binding=json.loads(Path('/tmp/dev09-c2-official-binding.json').read_bytes())
try:dev09_collect.requirement_rows(repo,Path('/tmp/dev09-c2-official-partial'),binding)
except KeyError as e:
 assert e.args==('ordinary_names',)
 print(json.dumps(dict(status='EXACT_C2_KEYERROR_REPRODUCED',execution_source=binding['source'],execution_tree=binding['tree'],error_class=type(e).__name__,missing_key=e.args[0],traceback=traceback.format_exc(),product_test_bodies_executed=False),indent=2))
else:raise AssertionError('EXPECTED_KEYERROR_NOT_REPRODUCED')
