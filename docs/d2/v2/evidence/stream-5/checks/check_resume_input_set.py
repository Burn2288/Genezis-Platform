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


def inventory(sha, selection):
    sha = git('rev-parse', '--verify', sha+'^{commit}').decode().strip()
    entries = {}
    for raw in git('ls-tree', '-rz', '--full-tree', sha).split(b'\0'):
        if not raw:
            continue
        meta, name = raw.split(b'\t', 1)
        mode, kind, oid = meta.decode().split()
        entries[name.decode()] = (mode, kind, oid)
    selected = set(selection['paths'])
    discovery = {}
    for directory in selection.get('directories', []):
        prefix = directory.rstrip('/')+'/'
        discovery[directory] = sorted(p for p in entries if p.startswith(prefix))
        selected.update(discovery[directory])
    for pattern in selection.get('globs', []):
        key='glob:'+pattern
        discovery[key]=sorted(p for p in entries if PurePosixPath(p).match(pattern))
        selected.update(discovery[key])
    rows = []
    for path in sorted(selected):
        if path not in entries:
            rows.append(dict(path=path, missing=True))
            continue
        mode, kind, oid = entries[path]
        if kind != 'blob' or mode not in ('100644', '100755'):
            raise ValueError('Only regular document inputs permitted: '+path)
        data = git('cat-file', 'blob', oid)
        rows.append(dict(path=path, mode=mode, kind=kind, git_blob=oid,
                         bytes=len(data), sha256=digest(data)))
    return dict(source_sha=sha, tree=git('rev-parse', sha+'^{tree}').decode().strip(),
                inputs=rows, discovery=discovery)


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
    args = parser.parse_args()
    selection = json.loads(args.selection.read_bytes())
    source = inventory(args.source_sha, selection)
    missing = [v['path'] for v in source['inputs'] if v.get('missing')]
    report = dict(source=source, selection=selection,
                  selection_sha256=digest(args.selection.read_bytes()),
                  checker_sha256=digest(Path(__file__).read_bytes()),
                  environment=environment(), missing_inputs=missing,
                  runtime='NOT_RUN', independent_acceptance='NOT_ASSIGNED',
                  boundary='Byte/dependency applicability only; no producer/reader/authority semantics verified.')
    checker_path = 'docs/d2/v2/evidence/stream-5/checks/'+Path(__file__).name
    report['execution_checker_in_source_selection'] = any(r['path'] == checker_path and r.get('sha256') == report['checker_sha256'] for r in source['inputs'])
    if args.delivery_sha:
        delivery = inventory(args.delivery_sha, selection)
        before = {r['path']: r for r in source['inputs']}
        after = {r['path']: r for r in delivery['inputs']}
        changed = sorted(p for p in before.keys() | after.keys() if before.get(p) != after.get(p))
        changed_discovery = sorted(p for p in source['discovery'] if source['discovery'][p] != delivery['discovery'][p])
        report.update(delivery_sha=delivery['source_sha'], delivery_tree=delivery['tree'],
                      changed_inputs=changed, changed_discovery=changed_discovery,
                      applicable_unchanged_selected_inputs=report['execution_checker_in_source_selection'] and not missing and not changed and not changed_discovery,
                      environment_comparison='Recorded current environment only; a later environment must be compared before rerun/reuse.')
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2)+'\n')
    print(json.dumps(dict(inputs=len(source['inputs']), missing=len(missing),
                          changed=len(report.get('changed_inputs', [])),
                          discovery_changed=len(report.get('changed_discovery', [])))))
    return bool(missing or report.get('changed_inputs') or report.get('changed_discovery'))


if __name__ == '__main__':
    raise SystemExit(main())
