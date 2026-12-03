#!/usr/bin/env python3
"""Metadata-only external C8 preparation. Never launches discovery/CI/product tests."""
import sys
sys.dont_write_bytecode = True
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tempfile

BASE = 'e235e7c64d75cbc8a2023b845ddb889b8168989c'
D2 = 'edc8f929ceea476e7a3a269e6417b69d10247f5f'
PROPOSED = 'PROPOSED_REQUIRES_CHIEF_FREEZE'
FROZEN = 'FROZEN_FOR_SINGLE_QUALIFICATION'
ROLES = ('default_inventory', 'feature_inventory', 'default_ignored', 'feature_ignored')
COUNTS = {'requirements': 68, 'r1_requirements': 21,
          'r2_admission_requirements': 8, 'column_budget_requirements': 2}

class MetadataError(Exception):
    pass

def need(ok, message):
    if not ok:
        raise MetadataError(message)

def environment():
    env = os.environ.copy()
    for name in ('PYTHONOPTIMIZE', 'PYTHONPATH', 'PYTHONHOME', 'PYTHONSTARTUP', 'PYTHONPYCACHEPREFIX', 'PYTHONSAFEPATH'):
        env.pop(name, None)
    env.update(PYTHONDONTWRITEBYTECODE='1', PYTHONNOUSERSITE='1', GIT_OPTIONAL_LOCKS='0')
    return env

def git(repo, *args):
    return subprocess.check_output(['git', '-c', 'core.fsmonitor=false', '-C', str(repo), *args],
                                   env=environment())

def clean(repo, source):
    need(git(repo, 'rev-parse', 'HEAD').decode().strip() == source, 'HEAD differs from exact source')
    need(not git(repo, 'diff', '--no-ext-diff', '--no-textconv', '--name-only'), 'dirty source')
    need(not git(repo, 'diff', '--cached', '--no-ext-diff', '--no-textconv', '--name-only'), 'staged source changes')
    need(not git(repo, 'ls-files', '--others', '--exclude-standard'), 'untracked source input')

def external(path, roots):
    need(not path.is_symlink(), 'symlink external argument')
    resolved = path.resolve()
    need(not any(resolved == root or resolved.is_relative_to(root) for root in roots),
         'input/output must be outside source and Git metadata')
    return resolved

def load_json(raw):
    def pairs(items):
        result = {}
        for key, value in items:
            need(key not in result, 'duplicate JSON key')
            result[key] = value
        return result
    return json.loads(raw, object_pairs_hook=pairs)

def parse_inventory(raw):
    text = raw.decode('utf-8')
    return re.findall(r'^(\S+): test$', text, re.M)

def safe_path(value):
    p = PurePosixPath(value)
    return bool(value) and not p.is_absolute() and '..' not in p.parts and p.as_posix() == value

def verify_metadata_inputs(repo, source):
    baseline_path = 'docs/development/DEV-08/fixtures/REGRESSION_BASELINE.json'
    baseline_raw = (repo / baseline_path).read_bytes()
    need(hashlib.sha256(baseline_raw).hexdigest() ==
         '298c0408f69ba6f95367d5dffb47b600081eea2d5f2da96fb7184bb8c9f4ac43',
         'baseline inventory anchor mismatch')
    baseline = load_json(baseline_raw)
    paths = set(baseline['program_sha256']) | {baseline_path}
    prefixes = ['docs/development/DEV-08/qualification',
                'docs/development/DEV-08/fixtures',
                'docs/development/DEV-07/qualification']
    for entry in git(repo, 'ls-tree', '-rz', source, '--', *prefixes).split(b'\0'):
        if not entry:
            continue
        header, path = entry.split(b'\t', 1)
        mode, kind, _ = header.split()
        need(mode in (b'100644', b'100755') and kind == b'blob', 'nonregular metadata source')
        paths.add(path.decode())
    directories = set(prefixes)
    for path in paths:
        need(safe_path(path), 'unsafe metadata path')
        file = repo / path
        need(file.is_file() and not file.is_symlink(), 'missing/symlink metadata input')
        need(file.read_bytes() == git(repo, 'show', source + ':' + path), 'metadata bytes differ from exact Git source')
        if path in baseline['program_sha256']:
            need(hashlib.sha256(file.read_bytes()).hexdigest() == baseline['program_sha256'][path],
                 'changed retained program input')
        if file.suffix == '.py':
            directories.add(file.parent.relative_to(repo).as_posix())
    # -B prevents writes, but Python can still read cached bytecode. Reject
    # ignored/untracked metadata shadows/caches rather than deleting source files.
    need(not git(repo, 'ls-files', '--others', '--', *sorted(directories)),
         'untracked or ignored metadata cache/shadow input')
    for directory in directories:
        need(not list((repo / directory).glob('__pycache__/*.pyc')),
             'metadata pycache must be absent in the pristine checkout')

# Runs only source-owned metadata functions (no run/collector/driver/test imports).
# A complete independently reconstructed expected proposal also prevents loss of
# nested legacy criteria or inventories when statuses are subsequently frozen.
VALIDATE = r'''
import sys;sys.dont_write_bytecode=True
if not __debug__:raise SystemExit('optimized metadata validation forbidden')
import ast,copy,json,re
from collections import Counter
from pathlib import Path
repo=Path(sys.argv[1]);source=sys.argv[2];proposal=Path(sys.argv[3])
sys.path.insert(0,str(repo/'docs/development/DEV-08/qualification'))
from dev08_common import baseline,source_tree,old_pins,new_pins,old_module,native_tamper_controls,DEV08
from dev08_inventory import full_paths,definitions
from dev08_native_facts import cases
parse=lambda p:re.findall(r'^(\S+): test$',Path(p).read_text(),re.M)
d,f,di,fi=[parse(p) for p in sys.argv[4:8]]
b=baseline(repo);tree=source_tree(repo,source);old=json.loads((repo/b['control_path']).read_bytes())
assert b['baseline']=='e235e7c64d75cbc8a2023b845ddb889b8168989c'
assert len(b['ordinary'])==290 and len(b['isolated_names'])==11
assert sum(b['isolated_name_executions'].values())==160 and len(b['program_sha256'])==39
counts={'requirements':68,'r1_requirements':21,'r2_admission_requirements':8,'column_budget_requirements':2}
assert b['requirements_counts']==counts
for k,n in counts.items():assert len(old[k])==n
assert Counter(fi)==Counter(b['isolated_names']) and not(Counter(di)-Counter(b['isolated_names']))
assert (Counter(di)|Counter(fi))==Counter(b['isolated_names'])
assert not(Counter(b['ordinary'])-(Counter(d)-Counter(di)))
assert not(Counter(b['ordinary'])-(Counter(f)-Counter(fi)))
assert not(Counter(di)-Counter(d)) and not(Counter(fi)-Counter(f))
extra=sorted(((Counter(f)-Counter(fi))-(Counter(d)-Counter(di))).elements())
op=old_pins(repo,source);np=new_pins(repo,source)
artifacts=old_module(repo,'s2_control_old_inventory','inventory.py').expected(repo)
assert artifacts==old['artifact_paths']
child=copy.deepcopy(old)
child.update(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,
 default_inventory=d,feature_inventory=f,program_sha256=op,
 approval={'kind':'NEW_DEV08_FREEZE_REQUIRED','historical_approval_not_reused':True})
child['artifact_paths']=artifacts
criteria=json.loads((repo/DEV08/'fixtures/S5_QUALIFICATION_DESIGN.json').read_bytes())['cases']
assert [c['group']for c in criteria]==list('ABCDEFGHIJKLMNOP')
rows=cases(repo);ids=[c['id']for c in rows];assert len(ids)==len(set(ids))
requirements=definitions(repo);assert len(requirements)==16
# Read the S3-declared names as literal AST metadata; never execute selfcheck.
sequences={}
def literal_names(node):
 if isinstance(node,(ast.Tuple,ast.List)):
  values=ast.literal_eval(node);assert all(type(v)is str for v in values);return tuple(values)
 if isinstance(node,ast.Name):return sequences[node.id]
 if isinstance(node,ast.BinOp)and isinstance(node.op,ast.Add):return literal_names(node.left)+literal_names(node.right)
 raise AssertionError('unsupported mandatory-name metadata')
for node in ast.parse((repo/DEV08/'qualification/dev08_selfcheck.py').read_text()).body:
 if isinstance(node,ast.Assign)and len(node.targets)==1 and isinstance(node.targets[0],ast.Name):
  name=node.targets[0].id
  if name in ('MANDATORY_HARDENING_TAMPER_NAMES','MANDATORY_FULL_TAMPER_NAMES'):
   sequences[name]=literal_names(node.value)
mandatory=sequences['MANDATORY_FULL_TAMPER_NAMES'];assert mandatory and len(mandatory)==len(set(mandatory))
tamper_controls=native_tamper_controls()
assert type(tamper_controls)is list and tamper_controls==sorted(mandatory)
assert 'docs/development/DEV-08/qualification/dev08_selfcheck.py'in np
assert 'docs/development/DEV-08/qualification/dev08_common.py'in np
expected=dict(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,
 baseline=b['baseline'],regression_binding=child,old_program_sha256=op,new_program_sha256=np,
 native_case_ids=ids,native_tamper_controls=tamper_controls,default_ignored=di,feature_ignored=fi,feature_only_ordinary=extra,
 requirement_ids=[c['id']for c in criteria],artifact_paths=sorted(full_paths(repo,artifacts,extra)),
 native_build_cfg='dev08_real_qualification',native_feature='dev07-isolated-harness',
 requirements=requirements,qualification_authority='Chief external exact-source freeze required',
 production_ready=False,achieved_level='NONE')
actual=json.loads(proposal.read_bytes());assert actual==expected
assert len(expected['artifact_paths'])==len(set(expected['artifact_paths']))
required=['unit_of_work.rs','unit_of_work/isolated.rs','record_version.rs','cas.rs','idempotency.rs','transaction_audit.rs','mod.rs']
for p in required:assert 'crates/runtime/src/postgres/'+p in np
assert 'crates/runtime/tests/dev08_transaction_real.rs' in np
assert '.github/workflows/dev08-qualification.yml' in np
print('EXACT_METADATA_PROPOSAL_VALIDATED_NO_EXECUTION')
'''

def main():
    need(__debug__, 'python -O is forbidden')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--source', required=True, help='exact frozen integrated X8, 40 lowercase hex')
    for role in ROLES:
        parser.add_argument('--' + role.replace('_', '-'), type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True, help='new external target; never overwritten')
    parser.add_argument('--chief-approval-ref', required=True,
                        help='fresh published Chief approval of this X8 and these four inventories')
    args = parser.parse_args()
    need(re.fullmatch('[0-9a-f]{40}', args.source) is not None, 'source must be exact40hex')
    need(bool(args.chief_approval_ref.strip()), 'fresh Chief approval reference required')
    repo = args.repo.resolve(strict=True)
    need(Path(git(repo, 'rev-parse', '--show-toplevel').decode().strip()).resolve() == repo, 'repo must be checkout root')
    metadata = []
    for option in ('--absolute-git-dir', '--git-common-dir'):
        p = Path(git(repo, 'rev-parse', option).decode().strip())
        metadata.append((repo / p).resolve() if not p.is_absolute() else p.resolve())
    roots = [repo, *metadata]
    output = external(args.output, roots)
    need(output.parent.is_dir() and not output.exists(), 'external target parent must exist; target must be new')
    clean(repo, args.source)
    need(not git(repo, 'ls-tree', '-r', '--name-only', args.source, '--',
                 'docs/development/DEV-08/control_binding.json',
                 'docs/development/DEV-07/qualification/control_binding.json'),
         'active control binding must remain outside X8')
    tree = git(repo, 'rev-parse', args.source + '^{tree}').decode().strip()
    need(git(repo, 'rev-parse', args.source + ':docs/d2/v2').decode().strip() == D2, 'frozen D2 mismatch')
    source_entries = git(repo, 'ls-tree', '-rz', args.source)
    verify_metadata_inputs(repo, args.source)
    input_bytes, input_hashes = {}, {}
    for role in ROLES:
        path = external(getattr(args, role), roots)
        need(path.is_file(), 'external inventory is not a regular file')
        input_bytes[role] = path.read_bytes()
        input_hashes[role] = hashlib.sha256(input_bytes[role]).hexdigest()
    d, f, di, fi = [parse_inventory(input_bytes[k]) for k in ROLES]
    need(bool(d) and bool(f) and bool(di) and bool(fi), 'empty/unrecognized inventory')
    need(not (Counter(di) - Counter(d)) and not (Counter(fi) - Counter(f)), 'ignored inventory not subset')
    # Snapshot externally supplied files, so CLI and independent validation consume
    # exactly the same bytes. No staging/cache/control binding is written in X8.
    with tempfile.TemporaryDirectory(prefix='.dev08-binding-', dir=output.parent) as tmp:
        staging = Path(tmp)
        snapshots = {}
        for role in ROLES:
            path = staging / (role + '.stdout')
            path.write_bytes(input_bytes[role]); snapshots[role] = path
        proposed_path = staging / 'proposed.json'
        script = repo / 'docs/development/DEV-08/qualification/dev08_control_proposal.py'
        argv = [sys.executable, '-B', '-s', str(script), '--repo', str(repo), '--source', args.source]
        for role in ROLES:
            argv.extend(['--' + role.replace('_', '-'), str(snapshots[role])])
        argv.extend(['--output', str(proposed_path)])
        proposal_run = subprocess.run(argv, cwd=repo, env=environment(), capture_output=True)
        need(proposal_run.returncode == 0, 'exact-source four-inventory proposal failed')
        validation = subprocess.run([sys.executable, '-B', '-s', '-c', VALIDATE, str(repo),
                                     args.source, str(proposed_path), *[str(snapshots[k]) for k in ROLES]],
                                    cwd=repo, env=environment(), capture_output=True)
        need(validation.returncode == 0, 'complete baseline/pins/criteria/output metadata check failed')
        binding = load_json(proposed_path.read_bytes())
        need(binding['source'] == args.source and binding['tree'] == tree and binding['baseline'] == BASE,
             'wrong exact source binding')
        need(binding['status'] == PROPOSED and binding['regression_binding']['status'] == PROPOSED,
             'proposal is not fresh/unfrozen')
        for key in ('old_program_sha256', 'new_program_sha256'):
            need(bool(binding[key]), 'empty consumed input map')
            for path, digest in binding[key].items():
                need(safe_path(path) and re.fullmatch('[0-9a-f]{64}', digest) is not None, 'bad pin entry')
                file = repo / path
                need(file.is_file() and not file.is_symlink(), 'nonregular consumed input')
                need(hashlib.sha256(file.read_bytes()).hexdigest() == digest, 'consumed input drift')
        need(all(safe_path(p) for p in binding['artifact_paths']), 'unsafe expected output path')
        baseline = load_json((repo / 'docs/development/DEV-08/fixtures/REGRESSION_BASELINE.json').read_bytes())
        old_control = load_json((repo / baseline['control_path']).read_bytes())
        need(args.chief_approval_ref != old_control.get('approval'), 'historical approval cannot be reused')
        approval = {'kind': 'CHIEF_DEV08_EXACT_SOURCE_SINGLE_RUN', 'reference': args.chief_approval_ref,
                    'source': args.source, 'tree': tree, 'inventory_sha256': input_hashes,
                    'historical_approval_not_reused': True,
                    'scope': 'single integrated qualification; no product/merge/deployment authority'}
        binding['status'] = FROZEN
        binding['regression_binding']['status'] = FROZEN
        binding['regression_binding']['approval'] = approval
        binding['qualification_authority'] = approval
        # No C8 SHA or this JSON's own digest is embedded. Git learns C8 later.
        clean(repo, args.source)
        verify_metadata_inputs(repo, args.source)
        need(git(repo, 'ls-tree', '-rz', args.source) == source_entries, 'source entries changed')
        raw = (json.dumps(binding, indent=2) + '\n').encode()
        fd = os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, 'O_NOFOLLOW', 0), 0o600)
        try:
            with os.fdopen(fd, 'wb') as stream:
                stream.write(raw); stream.flush(); os.fsync(stream.fileno())
        except BaseException:
            output.unlink(missing_ok=True)
            raise
    print(json.dumps({'status': 'EXTERNAL_C8_METADATA_PREPARED_NOT_LAUNCHED',
                      'source': args.source, 'tree': tree, 'output': str(output)}, sort_keys=True))

if __name__ == '__main__':
    try:
        main()
    except (MetadataError, OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print('CONTROL_METADATA_REJECTED: ' + str(error), file=sys.stderr)
        raise SystemExit(1)
