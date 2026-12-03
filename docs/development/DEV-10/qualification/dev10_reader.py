"""Portable Root artifact metadata reader; never a substitute for semantic qualification."""
import sys;sys.dont_write_bytecode=True
import argparse,json
from pathlib import Path
from reporting import require
from dev10_control import SCHEMA,validate_source_binding
from dev10_collect import metadata

def read_artifact(repo,output,binding,synthetic=False):
 require(binding['schema']==SCHEMA,'SCHEMA')
 if not synthetic:require(binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION','UNFROZEN')
 validate_source_binding(repo,binding);result,rows=metadata(output,binding,synthetic)
 return dict(status='DEV10_PORTABLE_ARTIFACT_METADATA_VERIFIED_SEMANTICS_NOT_CLAIMED',source=binding['source'],tree=binding['tree'],input_hashes_verified=len(result['hashes']),rows_observed=len(rows),semantic_qualification='NOT_PERFORMED_BY_THIS_READER',product_execution='NOT_RUN_BY_READER',ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 from dev10_diagnostics import failure
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args()
 try:print(json.dumps(read_artifact(a.repo.resolve(),a.output,json.loads(a.binding.read_bytes())),sort_keys=True))
 except Exception as e:print(json.dumps(failure('collect',1,e)));raise SystemExit(1)
