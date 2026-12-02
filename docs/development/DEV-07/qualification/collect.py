"""Read-only DEV07 final collector. No test execution or audit verdict."""
import argparse,hashlib,json,re,subprocess
from collections import Counter
from pathlib import Path
from privacy import Guard
BASE='06dd02ce55f27cd5c202ab285d6942adb286bc2a'
def validate(repo,output,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 source=binding['source'];tree=binding['tree']
 git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',source+'^{tree}').decode().strip()==tree
 r=json.loads((output/'RESULT.json').read_bytes());assert r['status']=='DEV07_ENGINEERING_CHECKS_COMPLETE'
 assert r['source']==source and r['tree']==tree and r['ready']is False
 historical=json.loads(git('show',BASE+':docs/development/DEV-06/evidence/final/RESULT.json'))
 old=historical['rust_tests']['ordinary_names'];assert len(old)==257
 assert not(Counter(old)-Counter(r['ordinary_names']))
 assert r['default_inventory']==binding['default_inventory'] and r['feature_inventory']==binding['feature_inventory']
 assert Counter(r['ordinary_names'])==Counter(r['default_inventory'])-Counter(r['default_ignored'])
 assert set(r['isolated_name_executions'])==set(r['default_ignored'])|set(r['feature_ignored'])
 assert all(count>0 for count in r['isolated_name_executions'].values())
 assert r['legacy_counts']=={'cli':89,'audit':9,'extra':31,'accepted_rust':209,'dev03_variants':66,'dev02_vectors':151,'findings':12,'audit86':86,'utc':106,'directory':49,'path':35}
 assert r['historical_isolated_invocations']==17 and r['old_A_N_rows']==35 and r['old_R2_rows']==14
 rows=json.loads((output/'REQUIREMENTS_RESULTS.json').read_bytes());assert {x['group']for x in rows}==set('ABCDEFGHIJKLMNOPQR')
 assert {x['id']for x in rows}==set(binding['requirement_ids'])
 assert all(x['actual']=='PASS'and x['actual_exit']==0 and x['evidence']for x in rows)
 assert r['cleanup_complete']is True and r['privacy_blocked']is False
 assert set(r['output_hashes'])==set(binding['artifact_paths'])-{'RESULT.json'}
 for path,digest in r['output_hashes'].items():
  assert not Path(path).is_absolute()and '..'not in Path(path).parts
  assert hashlib.sha256((output/path).read_bytes()).hexdigest()==digest
 return r
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for name in ('repo','output','binding','stage'):p.add_argument('--'+name,type=Path,required=True)
 a=p.parse_args();binding=json.loads(a.binding.read_bytes());r=validate(a.repo,a.output,binding);guard=Guard()
 assert not a.stage.exists();a.stage.mkdir(parents=True)
 for path in binding['artifact_paths']:
  file=a.output/path;assert file.is_file()and not file.is_symlink();data=file.read_bytes();guard.persist(a.stage/'evidence'/path,data)
 guard.persist(a.stage/'REVIEW_MANIFEST.json',(json.dumps({'status':'DEV07_ACTUAL_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING','source':binding['source'],'tree':binding['tree'],'artifacts':len(binding['artifact_paths']),'ready':False},indent=2)+'\n').encode())
 print('DEV07_ACTUAL_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING')
