"""Fresh-process unchanged DEV06 validation; never shares DEV07 privacy imports."""
import argparse,json,sys
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True);p.add_argument('--receipt',type=Path,required=True)
a=p.parse_args();folder=a.repo.resolve()/'docs/development/DEV-06/evidence'
sys.path.insert(0,str(folder))
import run_checks,privacy
assert Path(privacy.__file__).resolve()==folder/'privacy.py'
assert all(callable(getattr(privacy,name))for name in ('fixture_patterns','inspect','persist_checked'))
print(json.dumps(run_checks.verify_legacy(json.loads(a.receipt.read_bytes())),sort_keys=True))
