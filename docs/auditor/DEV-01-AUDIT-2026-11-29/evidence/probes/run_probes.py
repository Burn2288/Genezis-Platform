"""External DEV-01 audit probes. No project source or workspace modifications."""
import argparse
import importlib.metadata
import json
import os
from decimal import Decimal
from pathlib import Path
import subprocess

from jsonschema import Draft202012Validator, FormatChecker, validators


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--replay', type=Path, required=True)
    parser.add_argument('--cargo-home', type=Path, required=True)
    parser.add_argument('--rustup-home', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    out = args.output.resolve()
    if out.exists():
        parser.error('Use a new output directory')
    out.mkdir(parents=True)
    deps = args.replay.resolve() / 'target/debug/deps'
    rlibs = list(deps.glob('libgenezis_runtime-*.rlib'))
    assert len(rlibs) == 1, 'Ambiguous or missing runtime rlib'
    env = os.environ.copy()
    env.update(CARGO_HOME=str(args.cargo_home.resolve()),
               RUSTUP_HOME=str(args.rustup_home.resolve()))
    command = [str(args.cargo_home.resolve() / 'bin/rustc'), '+1.85.0',
               '--edition=2024', str(here / 'probe.rs'), '--extern',
               'genezis_runtime=' + str(rlibs[0]), '-L', 'dependency=' + str(deps),
               '-o', str(out / 'probe')]
    built = subprocess.run(command, env=env, capture_output=True, timeout=60)
    (out / 'build.stdout.txt').write_bytes(built.stdout)
    (out / 'build.stderr.txt').write_bytes(built.stderr)
    assert built.returncode == 0, built.stderr.decode(errors='replace')
    cases = json.loads((here / 'probe_cases.json').read_text())
    raw = ('\n'.join(c['input'] for c in cases) + '\n').encode()
    ran = subprocess.run([str(out / 'probe')], input=raw, capture_output=True, timeout=30)
    (out / 'probe.stdout.txt').write_bytes(ran.stdout)
    (out / 'probe.stderr.txt').write_bytes(ran.stderr)
    assert ran.returncode == 0
    lines = ran.stdout.decode().splitlines()
    assert len(lines) == len(cases)
    type_checker = Draft202012Validator.TYPE_CHECKER.redefine(
        'integer', lambda _c, v: not isinstance(v, bool) and (
            isinstance(v, int) or isinstance(v, Decimal) and v.is_finite()
            and v == v.to_integral_value()))
    validator_class = validators.extend(Draft202012Validator, type_checker=type_checker)
    schema_path = args.replay / 'source/docs/d2/v2/schemas/deployment-config.schema.json'
    validator = validator_class(json.loads(schema_path.read_text()), format_checker=FormatChecker())
    rows = []
    for case, answer in zip(cases, lines):
        errors = list(validator.iter_errors(json.loads(case['input'], parse_float=Decimal)))
        rows.append({'id': case['id'], 'expected_static': case['expected_static'],
                     'actual': answer, 'matched': answer.split(' ')[0] == case['expected_static'],
                     'schema_valid': not errors, 'bytes': len(case['input'].encode())})
    script = '''console.log(JSON.stringify({node:process.version,origins:
      ["127.0.0.1","127.1","2130706433","0x7f000001"].map(host=>{
        const input="https://"+host;return {input,origin:new URL(input).origin};})}));'''
    node = subprocess.run(['node', '-e', script], capture_output=True, timeout=10, check=True)
    origins = json.loads(node.stdout)
    assert len({v['origin'] for v in origins['origins']}) == 1
    result = {'source': 'a32fd788b43bff19634e12fd5e50f46c78a7f331',
              'instrumentation': 'External harness links unchanged runtime rlib from locked X build',
              'jsonschema_version': importlib.metadata.version('jsonschema'),
              'url_parser': origins, 'cases': rows,
              'matched': sum(r['matched'] for r in rows), 'total': len(rows)}
    (out / 'probe_results.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({'matched': result['matched'], 'total': result['total']}))
    return int(result['matched'] != result['total'])


if __name__ == '__main__':
    raise SystemExit(main())
