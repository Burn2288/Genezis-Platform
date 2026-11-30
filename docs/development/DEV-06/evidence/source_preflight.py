"""Source-only checker validation. Does not launch Rust/product/container tests."""
import ast
import json
from pathlib import Path
import sys
sys.dont_write_bytecode = True
BASE = Path(__file__).resolve().parent.parent
ROOT = BASE.parents[2]
sys.path.insert(0,str(BASE/'evidence'))
from prepare_manifest import inventories
from qualification_matrix import evaluate, BINDINGS
from run_checks import verify_legacy

for path in (BASE/'evidence').glob('*.py'):
    ast.parse(path.read_bytes(), filename=str(path))
artifacts, program = inventories()
assert json.loads((BASE/'evidence/artifact_paths.json').read_bytes()) == artifacts
assert json.loads((BASE/'evidence/program_paths.json').read_bytes()) == program
for path in program:
    assert (ROOT/path).is_file(), 'missing program input'
accepted = json.loads((ROOT/'docs/development/DEV-05/CORRECTION-R1/evidence/final/RESULT.json').read_bytes())
counts = verify_legacy(accepted)
assert counts['dev03_variants']==66 and counts['path']==35
rows = evaluate(BASE/'fixtures/requirements.json',[],{},{})
assert len(rows)==35 and all(row['actual']=='NOT_RUN' for row in rows)
source='\n'.join(path.read_text() for path in (ROOT/'crates/runtime').rglob('*.rs'))
for names in BINDINGS.values():
    for name in names:
        if name.isupper():continue
        assert 'fn '+name.split('::')[-1]+'(' in source, 'bound Rust function absent'
assert len(json.loads((BASE/'evidence/test_requirements.json').read_bytes())['accepted209_tests'])==209
print(json.dumps({'status':'SOURCE_PREFLIGHT_PASS_NOT_QUALIFICATION','artifacts':len(artifacts['final_paths']),
                  'program_inputs':len(program),'all35_missing_evidence_rejected':True,'product_executed':False}))
