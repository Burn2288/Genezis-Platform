"""Freeze/compare explicitly selected Git document inputs and discovery memberships.
No product imports or execution. Reports do not decide semantic acceptance.
"""
import argparse
import hashlib
import importlib.metadata
import json
import platform
import subprocess
import sys
import sysconfig
from pathlib import Path, PurePosixPath


def git(*args):
    return subprocess.check_output(['git', *args])


def digest(data):
    return hashlib.sha256(data).hexdigest()


def output_classification(selection):
    outputs = {}
    consumed = set(selection.get('paths', [])) | set(selection.get('consumed_oracles', []))
    for row in selection.get('non_consumed_outputs', []):
        path = row['path']
        parts = PurePosixPath(path).parts
        if (not path or path.startswith('/') or '..' in parts or
                str(PurePosixPath(path)) != path or any(c in path for c in '*?[]')):
            raise ValueError('Output must be an exact canonical relative path: '+path)
        if path in outputs or path in consumed:
            raise ValueError('Duplicate output or consumed input excluded: '+path)
        if path.endswith('.py') or any(p in parts for p in ['schemas','examples','checks','decisions']):
            raise ValueError('Script/schema/fixture/normative dependency cannot be output: '+path)
        if not all(row.get(k) for k in ['reason','owner','delivery_check','scope']):
            raise ValueError('Missing output reason/owner/delivery check/scope: '+path)
        if row.get('classification') == 'DELIVERY_PACKAGING_METADATA':
            if path not in ['docs/d2/v2/MANIFEST.json','docs/d2/v2/MACHINE_READABLE_INDEX.json']:
                raise ValueError('Unknown packaging metadata: '+path)
        elif row.get('classification') == 'UNCONSUMED_REPORT_OUTPUT':
            if not (path.startswith('docs/d2/v2/evidence/') and path.endswith(('.json','.md','.csv'))):
                raise ValueError('Report must be an exact evidence artifact: '+path)
        else:
            raise ValueError('Unknown output classification: '+path)
        outputs[path] = row
    return outputs


def compare(source, delivery):
    before = {r['path']: r for r in source['inputs']}
    after = {r['path']: r for r in delivery['inputs']}
    changed = sorted(p for p in before.keys() | after.keys() if before.get(p) != after.get(p))
    membership = sorted(p for p in source['discovery'] if source['discovery'][p] != delivery['discovery'][p])
    before_outputs = {r['path']:r for r in source['non_consumed_outputs']}
    after_outputs = {r['path']:r for r in delivery['non_consumed_outputs']}
    output_changes = sorted(p for p in before_outputs if before_outputs[p] != after_outputs[p])
    return dict(changed_inputs=changed, changed_discovery=membership,
                changed_non_consumed_outputs=output_changes,
                semantic_inputs_unchanged=not changed and not membership)


def inventory(sha, selection):
    sha = git('rev-parse', '--verify', sha+'^{commit}').decode().strip()
    entries = {}
    for raw in git('ls-tree', '-rz', '--full-tree', sha).split(b'\0'):
        if not raw:
            continue
        meta, name = raw.split(b'\t', 1)
        mode, kind, oid = meta.decode().split()
        entries[name.decode()] = (mode, kind, oid)
    outputs = output_classification(selection)
    selected = set(selection['paths']) | set(selection.get('consumed_oracles', []))
    discovery = {}
    for directory in selection.get('directories', []):
        prefix = directory.rstrip('/')+'/'
        discovery[directory] = sorted(p for p in entries if p.startswith(prefix) and p not in outputs)
        selected.update(discovery[directory])
    for pattern in selection.get('globs', []):
        key='glob:'+pattern
        discovery[key]=sorted(p for p in entries if PurePosixPath(p).match(pattern) and p not in outputs)
        selected.update(discovery[key])
    rows = []
    output_rows = []
    for path in sorted(selected | set(outputs)):
        if path not in entries:
            (output_rows if path in outputs else rows).append(dict(path=path, missing=True))
            continue
        mode, kind, oid = entries[path]
        if kind != 'blob' or mode not in ('100644', '100755'):
            raise ValueError('Only regular document inputs permitted: '+path)
        data = git('cat-file', 'blob', oid)
        (output_rows if path in outputs else rows).append(dict(path=path, mode=mode, kind=kind, git_blob=oid,
                         bytes=len(data), sha256=digest(data)))
    return dict(source_sha=sha, tree=git('rev-parse', sha+'^{tree}').decode().strip(),
                inputs=rows, discovery=discovery, non_consumed_outputs=output_rows, output_classification=outputs)


def environment():
    packages = sorted((d.metadata['Name'], d.version) for d in importlib.metadata.distributions())
    dependencies = []
    for name in ['jsonschema', 'jsonschema-specifications', 'referencing', 'rpds-py', 'attrs', 'typing-extensions', 'packaging']:
        try:
            distribution = importlib.metadata.distribution(name)
        except importlib.metadata.PackageNotFoundError:
            dependencies.append(dict(name=name, installed=False))
            continue
        files = []
        for item in distribution.files or []:
            if '__pycache__' in item.parts or item.suffix == '.pyc':
                continue
            path = distribution.locate_file(item)
            if path.is_file():
                files.append(dict(path=str(item), bytes=path.stat().st_size, sha256=digest(path.read_bytes())))
        dependencies.append(dict(name=name, version=distribution.version, files=files))
    stdlib = Path(sysconfig.get_path('stdlib')).resolve()
    stdlib_files = {}
    for module in list(sys.modules.values()):
        filename = getattr(module, '__file__', None)
        if filename:
            path = Path(filename).resolve()
            if path.is_file() and stdlib in path.parents and 'site-packages' not in path.parts:
                stdlib_files[path.relative_to(stdlib).as_posix()] = digest(path.read_bytes())
    return dict(python=sys.version, implementation=platform.python_implementation(),
                executable_sha256=digest(Path(sys.executable).read_bytes()),
                installed_python_distributions=packages, validator_dependency_files=dependencies, loaded_stdlib_files_sha256=stdlib_files,
                scope='Versions of entire installed distribution set; no product imported. '
                      'Semantic validators must additionally list actual imported helpers/fixtures in selection.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-sha', required=True)
    parser.add_argument('--selection', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--delivery-sha')
    parser.add_argument('--selection-git-path',default='docs/d2/v2/evidence/stream-5/RESUME_01_INPUT_SELECTION.json')
    args = parser.parse_args()
    selection = json.loads(args.selection.read_bytes())
    source = inventory(args.source_sha, selection)
    selection_pinned = any(r['path']==args.selection_git_path and r.get('sha256')==digest(args.selection.read_bytes()) for r in source['inputs'])
    missing = [v['path'] for v in source['inputs'] if v.get('missing')]
    report = dict(source=source, selection=selection,
                  selection_sha256=digest(args.selection.read_bytes()),
                  checker_sha256=digest(Path(__file__).read_bytes()),
                  environment=environment(), missing_inputs=missing, selection_in_source=selection_pinned,
                  runtime='NOT_RUN', independent_acceptance='NOT_ASSIGNED',
                  boundary='Byte/dependency applicability only; no producer/reader/authority semantics verified.')
    checker_path = 'docs/d2/v2/evidence/stream-5/checks/'+Path(__file__).name
    report['execution_checker_in_source_selection'] = any(r['path'] == checker_path and r.get('sha256') == report['checker_sha256'] for r in source['inputs'])
    if args.delivery_sha:
        delivery = inventory(args.delivery_sha, selection)
        delta = compare(source, delivery)
        report.update(delta, delivery_sha=delivery['source_sha'], delivery_tree=delivery['tree'],
                      applicable_unchanged_selected_inputs=selection_pinned and report['execution_checker_in_source_selection'] and not missing and delta['semantic_inputs_unchanged'],
                      packaging_verification='NOT_TRANSFERRED_FROM_SOURCE; chief must rerun byte/path/manifest/index checks on delivery Y. Source raw-Git proof is about X only.',
                      whole_git_guard='Additional chief guard required: unchanged selected semantic inputs alone does not classify every repository change.',
                      environment_comparison='Recorded current environment only; later reuse requires environment comparison.')
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')
    print(json.dumps(dict(inputs=len(source['inputs']), missing=len(missing),
                          changed=len(report.get('changed_inputs', [])),
                          discovery_changed=len(report.get('changed_discovery', [])))))
    return bool(missing or not selection_pinned or not report['execution_checker_in_source_selection'] or report.get('changed_inputs') or report.get('changed_discovery'))


if __name__ == '__main__':
    raise SystemExit(main())
