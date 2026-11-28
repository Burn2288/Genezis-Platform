"""Compose pinned Git documentation bytes; never runs source scripts or product code."""
import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path, PurePosixPath

PREFIX = 'docs/d2/v2/'


def git(*arguments):
    return subprocess.check_output(['git', *arguments])


def relative_path(value):
    path = PurePosixPath(value)
    if path.is_absolute() or '..' in path.parts or not path.parts or str(path) == '.':
        raise ValueError('Unsafe document path: ' + value)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', action='append', required=True, metavar='LABEL=GIT_REF')
    parser.add_argument('--override', action='append', default=[], metavar='RELATIVE_PATH=LABEL',
                        help='Explicit owner for a conflicting document path; no order-based replacement')
    parser.add_argument('--output', type=Path, required=True, help='New or empty package directory')
    args = parser.parse_args()
    if args.output.exists() and (not args.output.is_dir() or any(args.output.iterdir())):
        parser.error('Output must be new or empty; existing files are never overwritten')
    sources = {}
    for raw in args.source:
        label, separator, ref = raw.partition('=')
        if not separator or not re.fullmatch(r'[A-Za-z0-9_-]+', label) or label in sources:
            parser.error('Source needs a unique simple LABEL=GIT_REF')
        sources[label] = git('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').decode().strip()
    overrides = {}
    for raw in args.override:
        path, separator, label = raw.rpartition('=')
        if not separator or label not in sources:
            parser.error('Override must name a supplied source label')
        path = str(relative_path(path))
        if path in overrides:
            parser.error('Duplicate override path: ' + path)
        overrides[path] = label
    candidates = {}
    for label, sha in sources.items():
        count = 0
        for item in git('ls-tree', '-r', '-z', sha, '--', PREFIX).split(b'\0'):
            if not item:
                continue
            header, name = item.split(b'\t', 1)
            mode, kind, object_id = header.decode().split()
            path = name.decode('utf-8')
            if kind != 'blob' or mode not in {'100644', '100755'}:
                parser.error('Only ordinary documentation blobs are allowed: ' + path)
            relative = str(relative_path(path[len(PREFIX):]))
            if relative == 'SOURCE_MANIFEST.json':
                parser.error('Reserved output manifest path is already a source document')
            candidates.setdefault(relative, []).append({'label': label, 'source_sha': sha,
                'git_path': path, 'git_blob': object_id, 'git_mode': mode})
            count += 1
        if not count:
            parser.error('Source has no docs/d2/v2 payload: ' + label)
    if set(overrides) - set(candidates):
        parser.error('Override path not found in any source')
    selected = []
    for path, versions in sorted(candidates.items()):
        owner = overrides.get(path)
        if owner:
            matches = [item for item in versions if item['label'] == owner]
            if not matches:
                parser.error('Override owner does not supply path: ' + path)
            chosen = matches[0]
        elif len({item['git_blob'] for item in versions}) > 1:
            parser.error('Conflicting bytes require --override: ' + path)
        else:
            chosen = versions[0]
        data = git('cat-file', 'blob', chosen['git_blob'])
        # Check against the exact named source path as well as its tree object.
        if data != git('show', chosen['source_sha'] + ':' + chosen['git_path']):
            raise RuntimeError('Git tree/path mismatch: ' + path)
        selected.append((path, chosen, versions, data))
    args.output.mkdir(parents=True, exist_ok=True)
    inventory = []
    for path, chosen, versions, data in selected:
        target = args.output.joinpath(*PurePosixPath(path).parts)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        inventory.append({'path': path, **chosen, 'bytes': len(data),
                          'sha256': hashlib.sha256(data).hexdigest(),
                          'source_blob_equal': True, 'explicit_override': path in overrides,
                          'other_declared_sources': [item for item in versions if item != chosen]})
    single_source = len(set(sources.values())) == 1
    manifest = {'kind': 'SINGLE_PINNED_GIT_DOCUMENT_TREE' if single_source else 'EXPLICIT_MIXED_SOURCE_OVERLAY', 'sources': list(sources.values()),
                'source_labels': sources, 'files': inventory,
                'limits': ('Exact docs/d2/v2 subset of one pinned Git commit; document bytes only, not a runtime/build/semantic PASS.' if single_source else 'Document bytes only; not one integrated Git commit/tree or a runtime/build/semantic PASS. Conflicting bytes require explicit owner selection.')}
    payload = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    (args.output / 'SOURCE_MANIFEST.json').write_bytes(payload)
    print(json.dumps({'files': len(inventory), 'source_labels': sources,
                      'manifest_sha256': hashlib.sha256(payload).hexdigest(),
                      'runtime': 'NOT_RUN', 'implementation': 'NONE'}))


if __name__ == '__main__':
    main()
