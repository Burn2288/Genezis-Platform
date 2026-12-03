"""Fail-closed DEV09 execution preflight; no premature full-run entry point."""
import argparse,json
from pathlib import Path
from dev09_common import git,ROOT
from dev09_binding import validate_binding

def preflight(repo,binding):
 assert __debug__
 repo=repo.resolve();validate_binding(repo,binding)
 assert git(repo,'rev-parse','HEAD').decode().strip()==binding['source']
 for args in [('diff','--name-only'),('diff','--cached','--name-only'),('ls-files','--others','--exclude-standard')]:assert not git(repo,*args),'DIRTY_SOURCE'
 for p in [ROOT/'API_SEAMS.md','crates/runtime/tests/dev09_dispatch_real.rs','.github/workflows/dev09-qualification.yml']:assert (repo/p).is_file(),'MISSING_AGREED_INPUT:'+str(p)
 raise RuntimeError('NOT_RUN:EXECUTION_ADAPTER_PENDING_APPROVED_SEAMS_AND_CHIEF_FREEZE')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args();assert a.qualification_authorized;preflight(a.repo.resolve(),json.loads(a.binding.read_bytes()))
