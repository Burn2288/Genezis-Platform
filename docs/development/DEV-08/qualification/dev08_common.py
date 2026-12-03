"""DEV08 source binding; old regression authority and bytes remain explicit."""
import hashlib,json,re,subprocess,sys
from pathlib import Path
DEV08=Path('docs/development/DEV-08');OLD=Path('docs/development/DEV-07/qualification')
BASE='e235e7c64d75cbc8a2023b845ddb889b8168989c'
BASELINE_SHA256='298c0408f69ba6f95367d5dffb47b600081eea2d5f2da96fb7184bb8c9f4ac43'
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args])
def baseline(repo):
 raw=(repo/DEV08/'fixtures/REGRESSION_BASELINE.json').read_bytes();assert hashlib.sha256(raw).hexdigest()==BASELINE_SHA256
 b=json.loads(raw);assert len(b['ordinary'])==290 and len(b['isolated_names'])==11 and sum(b['isolated_name_executions'].values())==160 and len(b['program_sha256'])==39
 for key in ('control','result'):assert hashlib.sha256((repo/b[key+'_path']).read_bytes()).hexdigest()==b[key+'_sha256']
 return b
def old_pins(repo,source):
 b=baseline(repo)
 for path,h in b['program_sha256'].items():
  raw=git(repo,'show',source+':'+path);assert hashlib.sha256(raw).hexdigest()==h and (repo/path).read_bytes()==raw,'CHANGED_OLD_INPUT:'+path
 return b['program_sha256']
def source_tree(repo,source):
 assert re.fullmatch('[0-9a-f]{40}',source)
 allowed={'AGENTS.md','crates/runtime/src/postgres/unit_of_work.rs','crates/runtime/src/postgres/record_version.rs','crates/runtime/src/postgres/cas.rs','crates/runtime/src/postgres/idempotency.rs','crates/runtime/src/postgres/transaction_audit.rs','crates/runtime/src/postgres/mod.rs','crates/runtime/src/postgres/connection.rs','crates/runtime/tests/dev08_transaction_real.rs','.github/workflows/dev08-qualification.yml'}
 for path in git(repo,'diff','--name-only',BASE,source).decode().splitlines():assert path in allowed or path.startswith(('docs/development/DEV-08/','crates/runtime/src/postgres/unit_of_work/')),'OUT_OF_SCOPE_SOURCE_CHANGE:'+path
 tree=git(repo,'rev-parse',source+'^{tree}').decode().strip();assert git(repo,'merge-base','--is-ancestor',BASE,source)==b''
 assert git(repo,'rev-parse',source+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
 old_pins(repo,source);return tree
def new_pins(repo,source):
 entries=git(repo,'ls-tree','-r','--name-only',source,'--',(DEV08/'qualification').as_posix(),(DEV08/'fixtures').as_posix(),'crates/runtime/tests/dev08_transaction_real.rs','.github/workflows/dev08-qualification.yml','docs/development/DEV-08/API_SEAMS.md','docs/development/DEV-08/OWNERSHIP.md','docs/development/DEV-08/CRITERIA.md','docs/development/DEV-08/REQUIREMENTS_MATRIX.md','docs/development/DEV-08/ENGINEER_PROMPT.txt','crates/runtime/src/postgres/unit_of_work.rs','crates/runtime/src/postgres/unit_of_work','crates/runtime/src/postgres/record_version.rs','crates/runtime/src/postgres/cas.rs','crates/runtime/src/postgres/idempotency.rs','crates/runtime/src/postgres/transaction_audit.rs','crates/runtime/src/postgres/mod.rs').decode().splitlines();result={}
 for path in entries:
  assert '/__pycache__/'not in path and not path.endswith(('.pyc','.so','.rlib','.key'))
  raw=git(repo,'show',source+':'+path);assert (repo/path).read_bytes()==raw;result[path]=hashlib.sha256(raw).hexdigest()
 return result
def old_module(repo,name,file):
 import importlib.util
 sys.path.insert(0,str(repo/OLD));spec=importlib.util.spec_from_file_location(name,repo/OLD/file);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

# Historical full-package controls are mandatory even when new owner controls grow.
NATIVE_BASE_TAMPER_CONTROLS=frozenset({
 'wrong-source','wrong-tree','wrong-status','duplicate-case','missing-case',
 'raw-test-failed','extra-exec','listener','wrong-database','truncated-authority-column',
 'forged-facts-count','runtime-root','backend-left','cleanup-false','wrong-pg-version',
 'missing-output','extra-output','lost-update-version','payload-corruption',
 'partial-audit','wrong-scope-join','wrong-safe-result-version','ack-not-held',
 'false-confirmed-after-ack-loss',
})
# Exact additions published by S3 source 2134437bba7262a5752fbcd24a5a03d84d07d665.
NATIVE_HARDENING_TAMPER_CONTROLS=frozenset({
 'wrong-commit-knowledge','replay-timestamp-extension','exceeded-cleanup-budget',
 'cleanup-timeout-over-cap','cleanup-timeout-over-remaining','cleanup-nonfinite-elapsed',
 'cleanup-attempt-sequence','missing-uow-timing-deadline','forged-uow-timing-deadline',
 'missing-uow-timing-cancellation','forged-uow-timing-cancellation',
 'duplicate-uow-timing-deadline','unexpected-uow-timing',
})
def native_tamper_controls():
 """Exact full-run receipt contract; targeted-only subset-not-full is not a full control."""
 return sorted(NATIVE_BASE_TAMPER_CONTROLS|NATIVE_HARDENING_TAMPER_CONTROLS)
def verify_native_selfcheck(receipt,expected):
 assert expected==native_tamper_controls()
 assert receipt['status']=='DEV08_ACTUAL_PACKAGE_TAMPER_CONTROLS_PASSED'and receipt['product_tests_reexecuted']is False
 names=receipt['rejected'];assert type(names)is list and len(names)==len(set(names))and set(names)==set(expected)
