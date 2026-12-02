"""Additional controls through an instrumented COPY of the saved auditor harness.
Time delay remains external strace injection; no production hook or clock override.
"""
import argparse
from pathlib import Path
import subprocess
import sys


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source-fixtures", type=Path, required=True)
    p.add_argument("--program", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--material", type=Path, required=True)
    a = p.parse_args()
    source = (a.program / "fixtures/audit/probes.py").read_text()
    marker = 's=s.replace(needle,needle+extra)'
    assert source.count(marker) == 1
    extra = (a.program / "fixtures/extra_mutations.pyfrag").read_text()
    source = source.replace(marker, "extra += " + repr(extra) + "\n" + marker)
    start = source.index('cases=[("control",')
    end = source.index('\n(root/"fixtures/cli_cases.json")', start)
    source = source[:start] + "cases=[]\n" + source[end:]
    old = '(root/"fixtures/cli_cases.json").write_text(json.dumps([{\"id\":i,\"exit\":e,\"mutation\":\"none\",\"audit\":a} for i,e,a in cases]))'
    assert source.count(old) == 1
    matrix = str((a.program / "fixtures/extra_cases.json").resolve())
    source = source.replace(old, '(root/"fixtures/cli_cases.json").write_bytes(pathlib.Path(' + repr(matrix) + ').read_bytes())\ncases=json.loads((root/"fixtures/cli_cases.json").read_bytes())')
    source = source.replace('if case.get("audit")=="key_crosses_expiry":', 'if case.get("audit") in ("key_crosses_expiry","key_stays_current","key_crosses_fractional_expiry"):')
    # Capture actual synthetic provisioning bytes, including compact raw numbers.
    capture = '''s=s.replace('return {"uid": os.getuid(), "context": context,', 'return {"r1_context_wire_hex":CONTEXT.read_bytes().hex(),"r1_registry_wire_hex":REGISTRY.read_bytes().hex(),"r1_authorization_sha256":sha(AUTH.read_bytes()),"uid": os.getuid(), "context": context,')
'''
    assert source.count('cp.write_text(s)') == 1
    source = source.replace('cp.write_text(s)', capture + 'cp.write_text(s)')
    wrapper = a.output.parent / (a.output.name + "-external-probes.py")
    wrapper.write_text(source)
    return subprocess.run([sys.executable, str(wrapper), str(a.source_fixtures), str(a.output), str(a.binary), str(a.material)]).returncode


if __name__ == "__main__":
    raise SystemExit(main())
