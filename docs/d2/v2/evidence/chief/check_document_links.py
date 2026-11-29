"""Check local Markdown destinations and declared fragments; no network/runtime."""
import argparse
import hashlib
import json
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--root', type=Path, required=True)
parser.add_argument('--repo-root', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--source-sha', required=True)
args = parser.parse_args()
root, repo = args.root.resolve(), args.repo_root.resolve()
assert root.is_relative_to(repo)
failures, inputs = [], []
counts = {'markdown_files': 0, 'local_links': 0, 'external_links_not_checked': 0,
          'markdown_fragments': 0, 'json_pointers': 0}

def prose(path):
    text = path.read_text(encoding='utf-8-sig')
    return re.sub(r'^(```|~~~).*?^\1[^\n]*$', '', text, flags=re.M | re.S)

def anchors(path):
    text = prose(path)
    found = set(re.findall(r'<a\s+(?:id|name)=["\']([^"\']+)', text))
    seen = {}
    for line in text.splitlines():
        match = re.match(r'^#{1,6}\s+(.+?)\s*#*$', line)
        if not match:
            continue
        label = re.sub(r'<[^>]+>', '', match[1]).lower()
        slug = re.sub(r'[^\w\- ]', '', label).replace(' ', '-')
        number = seen.get(slug, 0)
        seen[slug] = number + 1
        found.add(slug + ('-' + str(number) if number else ''))
    return found

for source in sorted(root.rglob('*.md')):
    counts['markdown_files'] += 1
    inputs.append({'path': source.relative_to(repo).as_posix(),
                   'sha256': hashlib.sha256(source.read_bytes()).hexdigest()})
    for match in re.finditer(r'!?\[[^\]\n]+\]\((<[^>]+>|[^\s)]+)(?:\s+"[^"]*")?\)', prose(source)):
        raw = match[1].strip('<>')
        uri = urlsplit(raw)
        if uri.scheme or uri.netloc:
            counts['external_links_not_checked'] += 1
            continue
        counts['local_links'] += 1
        target = (source.parent / unquote(uri.path)).resolve() if uri.path else source
        reason = None
        if not target.is_relative_to(repo):
            reason = 'OUTSIDE_SNAPSHOT'
        elif not target.exists():
            reason = 'TARGET_ABSENT'
        elif uri.fragment and target.is_file():
            fragment = unquote(uri.fragment)
            if target.suffix.lower() == '.md':
                counts['markdown_fragments'] += 1
                if fragment not in anchors(target):
                    reason = 'MARKDOWN_ANCHOR_ABSENT'
            elif target.suffix.lower() == '.json' and fragment.startswith('/'):
                counts['json_pointers'] += 1
                try:
                    item = json.loads(target.read_text(encoding='utf-8-sig'))
                    for part in fragment[1:].split('/'):
                        key = part.replace('~1', '/').replace('~0', '~')
                        item = item[int(key)] if isinstance(item, list) else item[key]
                except (KeyError, IndexError, ValueError, TypeError):
                    reason = 'JSON_POINTER_ABSENT'
        if reason:
            failures.append({'source': source.relative_to(repo).as_posix(),
                             'destination': raw, 'reason': reason})

result = {'scope': 'LOCAL_MARKDOWN_DESTINATIONS_AND_EXPLICIT_FRAGMENTS',
          'checker_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
          'source_sha': args.source_sha, 'counts': counts, 'failures': failures,
          'inspected_markdown': inputs, 'runtime': 'NOT_RUN',
          'limits': 'Inline Markdown links outside fenced blocks; GitHub heading approximation. No external HTTP status, prose truth, rendered layout, or runtime verification. Historical source-pinned evidence may require its original snapshot.'}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps({'counts': counts, 'failures': len(failures)}, ensure_ascii=False))
raise SystemExit(bool(failures))
