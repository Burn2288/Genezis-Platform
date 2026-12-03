"""Independent framework checks; semantic completion deliberately unavailable until seams."""
import argparse,json,sys
from pathlib import Path,PurePosixPath
from dev09_common import *
from dev09_binding import validate_binding
from dev09_inventory import cases

def recorded_regression_argv(argv):
 assert type(argv)is list and len(argv)==9 and all(type(v)is str and v for v in argv)
 assert argv[2::2]==['--repo','--binding','--output','--qualification-authorized']
 for index in (0,1,3,5,7):
  raw=argv[index];p=PurePosixPath(raw)
  assert p.is_absolute()and p.anchor=='/'and '..'not in p.parts and str(p)==raw and '\\'not in raw and '\x00'not in raw
 assert argv[1]==str(PurePosixPath(argv[3])/'docs/development/DEV-08/qualification/dev08_run.py')

def verify_outputs(output,binding):
 assert output.is_dir()and not output.is_symlink()
 actual=[]
 for p in output.rglob('*'):
  assert not p.is_symlink(),'SYMLINK_OUTPUT'
  if p.is_file():actual.append(p.relative_to(output).as_posix())
  else:assert p.is_dir(),'NONREGULAR_OUTPUT'
 assert sorted(actual)==binding['artifact_paths'],'OUTPUT_SET_MISMATCH'
 result=json.loads((output/'RESULT.json').read_bytes())
 assert result['source']==binding['source']and result['tree']==binding['tree']
 assert result['production_ready']is False and result['achieved_level']=='NONE'and result['ready']is False
 assert not result['missing_outputs']
 assert set(result['output_hashes'])==set(actual)-{'RESULT.json'}
 for p,h in result['output_hashes'].items():assert sha((output/safe_path(p)).read_bytes())==h,'OUTPUT_HASH:'+p
 return result

def validate(repo,output,binding):
 repo=repo.resolve();validate_binding(repo,binding);result=verify_outputs(output,binding)
 # Reuse pinned existing privacy policy, not a weaker new list of secret patterns.
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
 from privacy import Guard
 guard=Guard()
 for p in binding['artifact_paths']:guard.inspect((output/p).read_bytes())
 rows=json.loads((output/'REQUIREMENTS_RESULTS.json').read_bytes())
 assert len(rows)==18 and {r['requirement_id']for r in rows}==set(binding['requirement_ids'])
 for row in rows:
  assert row['source_sha']==binding['source']and row['actual']=='PASS'and type(row['exit_status'])is int and row['exit_status']==0
  assert row['normative_source']and row['expected']and row['evidence_path']
  assert set(row['evidence_path'])<=set(binding['artifact_paths'])
 # Metadata, producer PASS, hashes and row counts cannot prove dispatch/PG semantics.
 # No completion result can escape until actual trace/PG/retained-regression adapters land.
 raise RuntimeError('NOT_RUN:DEV09_SEMANTIC_ADAPTER_PENDING_APPROVED_SEAMS')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','binding'):p.add_argument('--'+n,type=Path,required=True)
 a=p.parse_args();print(json.dumps(validate(a.repo.resolve(),a.output,json.loads(a.binding.read_bytes())),sort_keys=True))
