"""Retained-completion metadata/utility guards; no product execution."""
import sys;sys.dont_write_bytecode=True
import argparse,copy,json,subprocess,os
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'qualification'))
import dev09_completion as c

def workflow(raw):
 wf=json.loads(raw);assert wf['on']=={'push':{'branches':['auditor/dev09-approved-qualification-c3'],'paths':[c.WORKFLOW,str(c.ROOT/'qualification/completion_control.json')]}}
 assert wf['permissions']=={'contents':'read','actions':'read'}
 job=wf['jobs']['complete'];assert job['if']=="${{ github.event_name == 'push' && github.ref == 'refs/heads/auditor/dev09-approved-qualification-c3' }}"
 steps=job['steps'];ids={s['id']:s for s in steps if 'id'in s}
 assert 'FROZEN_RETAINED_READONLY'in ids['binding']['run']and "os.environ['GITHUB_WORKFLOW_SHA']"in ids['binding']['run']
 assert "b['program_sha256'][w]"in ids['binding']['run']
 paths={s['with']['path']:s['with']['ref']for s in steps if s.get('uses','').startswith('actions/checkout@')}
 assert paths['execution']==c.EXECUTION['source']and paths['execution-control']==c.EXECUTION['control']
 assert paths['verifier']=='${{ steps.binding.outputs.verifier_source }}'and paths['candidate']=='${{ steps.binding.outputs.applicable_candidate_source }}'
 assert '15754262387/zip'in ids['download']['run']and c.EXECUTION['zip_sha256']in ids['download']['run']
 assert 'strace -f'in ids['completion']['run']and 'dev09_completion.py complete'in ids['completion']['run']
 assert 'dev09_completion.py seal'in ids['collector']['run']and 'dev09_completion.py collect'in ids['collector']['run']
 assert ids['diagnostics']['if']=='${{ failure() }}'
 assert steps[-1]['if']=="${{ always() && steps.diagnostics.outcome == 'success' }}"
 text=json.dumps(wf)
 assert 'dev09_run.py'not in text and 'dev09_native_driver.py'not in text and '--local-review'not in text
 return wf

def main(repo):
 raw=(repo/c.WORKFLOW).read_bytes();workflow(raw);rejected=[]
 def reject(name,fn):
  try:fn()
  except (AssertionError,KeyError,ValueError):rejected.append(name)
  else:raise AssertionError('ACCEPTED:'+name)
 for name,old,new in [('c2-trigger',b'qualification-c3',b'qualification-c2'),('workflow-pin',b'GITHUB_WORKFLOW_SHA',b'UNBOUND_SHA'),('wrong-execution',c.EXECUTION['source'].encode(),b'0'*40),('wrong-zip',c.EXECUTION['zip_sha256'].encode(),b'0'*64),('producer-rerun',b'dev09_completion.py complete',b'dev09_run.py complete'),('missing-collector',b'dev09_completion.py collect',b'dev09_completion.py seal')]:reject(name,lambda old=old,new=new:workflow(raw.replace(old,new)))
 old=c.entries(repo,c.EXECUTION['source']);new=c.entries(repo,c.head(repo));c.check_entries(old,new)
 for label,prefix in [('runtime','crates/runtime/src/'),('fixture','docs/development/DEV-09/fixtures/'),('old-program','docs/development/DEV-08/qualification/'),('toolchain','rust-toolchain'),('cargo','Cargo.lock'),('d2','docs/d2/v2/')]:
  matches=[p for p in old if p.startswith(prefix)]
  if not matches and label=='toolchain':matches=[p for p in old if 'toolchain'in p]
  assert matches,label
  bad=copy.deepcopy(new);bad[matches[0]][2]='0'*40;reject('input-delta-'+label,lambda bad=bad:c.check_entries(old,bad))
 bad=copy.deepcopy(new);bad.pop(next(iter(old)));reject('deleted-input',lambda:c.check_entries(old,bad))
 bad=copy.deepcopy(new);bad['unlisted']=['100644','blob','0'*40];reject('unexpected-addition',lambda:c.check_entries(old,bad))
 schema=json.loads((repo/c.SCHEMA).read_bytes());c.schema_check(c.EXECUTION,schema['$defs']['execution'],schema['$defs'])
 bad=dict(c.EXECUTION,source='0'*40);reject('schema-wrong-execution',lambda:c.schema_check(bad,schema['$defs']['execution'],schema['$defs']))
 reject('trace-product-child',lambda:c.trace_check(b'1 execve("/usr/bin/cargo", ["cargo", "test"], 0x1 /* 0 vars */) = 0\n',Path('/workspace/s5-dev09-c2')))
 reject('trace-failed-product-attempt',lambda:c.trace_check(b'1 execve("/usr/bin/cargo", ["cargo", "test"], 0x1 /* 0 vars */) = -1 ENOENT (No such file)\n',Path('/workspace/s5-dev09-c2')))
 fake=lambda argv:('1 execve("/usr/bin/python3", '+json.dumps(argv)+', 0x1 /* 0 vars */) = 0\n').encode()
 reject('trace-wrong-entry-mode',lambda:c.trace_check(fake(['python3',str(repo/c.PROGRAM),'--help']),Path('/workspace/s5-dev09-c2')))
 reject('trace-missing-legacy-summary',lambda:c.trace_check(fake(['python3',str(repo/c.PROGRAM),'complete']),Path('/workspace/s5-dev09-c2')))
 reject('trace-no-completion-entrypoint',lambda:c.trace_check(b'1 execve("/usr/bin/git", ["git", "status"], 0x1 /* 0 vars */) = 0\n',Path('/workspace/s5-dev09-c2')))
 # An actual trace must remain checkable in another Linux checkout layout.
 args=['python3','/historical/verifier/'+c.PROGRAM,'complete','--execution-repo','/historical/execution','--candidate-repo','/historical/candidate','--verifier-repo','/historical/verifier','--execution-binding','/historical/control/c2.json','--control','/historical/control/c3.json','--archive','/historical/input.zip','--output','/historical/core']
 line=lambda exe,argv:'1 execve("'+exe+'", '+json.dumps(argv)+', 0x1 /* 0 vars */) = 0\n'
 sample=(line('/usr/bin/python3',args)+line('/usr/bin/git',['git','status'])+line('/usr/bin/python3',['python3','/historical/execution/docs/development/DEV-07/qualification/legacy_summary.py','--repo','/historical/execution','--receipt','/historical/private/RESULT.json'])).encode()
 assert c.trace_check(sample,Path('/different/current/execution'))['historical_paths_relabelled']is False
 reject('trace-execution-root-mismatch',lambda:c.trace_check(sample.replace(b'/historical/execution/docs',b'/different/execution/docs').replace(b'"/historical/execution", "--receipt"',b'"/different/execution", "--receipt"'),Path('/different/current/execution')))
 c.audited_children(Path('/workspace/s5-dev09-c2'))
 reject('audit-product-subprocess',lambda:subprocess.run(['/usr/bin/cargo','--version']))
 reject('audit-shell-execution',lambda:os.system('true'))
 from dev09_completion_selfcheck import NAMES
 assert len(NAMES)==len(set(NAMES))==25
 return dict(status='COMPLETION_METADATA_CHECKS_VERIFIED',source=c.head(repo),tree=c.tree(repo,c.head(repo)),negative_checks=rejected,dedicated_selfcheck_names=list(NAMES),product_test_bodies_executed=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);a=p.parse_args();print(json.dumps(main(a.repo.resolve()),indent=2))
