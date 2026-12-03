"""Exact Git-source workflow metadata checks; no test bodies, CI or control freeze."""
import sys;sys.dont_write_bytecode=True
import argparse,hashlib,json,re,subprocess
from pathlib import Path
import yaml
WORKFLOW='.github/workflows/dev09-qualification.yml'
CONTROL='docs/development/DEV-09/qualification/control_binding.json'
PROGRAMS=['docs/development/DEV-09/qualification/dev09_run.py','docs/development/DEV-09/qualification/dev09_collect.py','docs/development/DEV-09/qualification/dev09_diagnostics.py']
def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args])
def sha(raw):return hashlib.sha256(raw).hexdigest()
def layout(raw,entries):
 text=raw.decode();wf=yaml.safe_load(raw);trigger=wf.get('on',wf.get(True))
 assert trigger['push']['branches']==['auditor/dev09-approved-qualification-c2']
 assert text.count('refs/heads/auditor/dev09-approved-qualification-c2')==2
 steps=wf['jobs']['qualify']['steps'];byid={s['id']:s for s in steps if 'id' in s}
 assert byid['diagnostics']['if']=="${{ failure() && (steps.runner.outcome == 'failure' || steps.collector.outcome == 'failure') }}"
 assert steps[-1]['if']=="${{ always() && steps.diagnostics.outcome == 'success' }}"
 assert steps[-1]['with']['path']=='${{ runner.temp }}/dev09-partial'
 assert trigger['push']['paths']==[WORKFLOW,CONTROL]
 assert set(trigger)=={'push','workflow_dispatch'}and wf['permissions']=={'contents':'read'}
 env=wf['jobs']['qualify']['env']['DEV09_CONTROL_PATH']
 selected=re.fullmatch(r"\$\{\{ github.event_name == 'push' && '([^']+)' \|\| inputs.control_path \}\}",env);assert selected and selected[1]==CONTROL
 programs=re.findall(r'python3 source/(\S+\.py) \\',text)
 assert programs==PROGRAMS
 assert all(p in entries and entries[p][:2]==('100644','blob')for p in programs)
 assert 'docs/development/DEV-08/'not in text
 assert "wf='"+WORKFLOW+"'"in text
 assert "for key in ('old_program_sha256','new_program_sha256')"in text
 assert "hashlib.sha256((Path('control')/wf).read_bytes()).hexdigest()==b['new_program_sha256'][wf]"in text
 assert "os.environ['GITHUB_WORKFLOW_SHA']+':'+wf"in text
 assert "for p,h in b[key].items():assert hashlib.sha256((Path('source')/p).read_bytes()).hexdigest()==h"in text
 return wf

def equal_pins(source_bytes,control_bytes,executed_workflow_bytes,pin):
 assert sha(source_bytes)==sha(control_bytes)==sha(executed_workflow_bytes)==pin

def main(repo,source):
 assert re.fullmatch('[0-9a-f]{40}',source)
 assert git(repo,'rev-parse','HEAD').decode().strip()==source
 raw=git(repo,'show',source+':'+WORKFLOW);entries={}
 for row in git(repo,'ls-tree','-r','-z',source).split(b'\0'):
  if row:
   meta,path=row.split(b'\t',1);entries[path.decode()]=tuple(meta.decode().split())
 wf=layout(raw,entries)
 sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
 from dev09_common import source_pins
 pins=source_pins(repo,source);assert pins[WORKFLOW]==sha(raw)
 # No actual C9 is created: model only the byte equations enforced by workflow.
 equal_pins(raw,raw,raw,pins[WORKFLOW]);rejected=[]
 def reject(name,fn):
  try:fn()
  except AssertionError:rejected.append(name)
  else:raise AssertionError('ACCEPTED:'+name)
 reject('immutable-c1-branch',lambda:layout(raw.replace(b'auditor/dev09-approved-qualification-c2',b'auditor/dev09-approved-qualification'),entries))
 reject('missing-failure-publisher-condition',lambda:layout(raw.replace(b"failure() && (steps.runner.outcome",b"success() && (steps.runner.outcome"),entries))
 reject('wrong-partial-artifact-path',lambda:layout(raw.replace(b'path: ${{ runner.temp }}/dev09-partial',b'path: ${{ runner.temp }}/dev09-actual'),entries))
 reject('old-stage-program-path',lambda:layout(raw.replace(PROGRAMS[0].encode(),PROGRAMS[0].replace('DEV-09','DEV-08').encode()),entries))
 reject('wrong-push-control-path',lambda:layout(raw.replace(('      - '+CONTROL).encode(),('      - '+CONTROL.replace('DEV-09','DEV-08')).encode()),entries))
 reject('wrong-env-control-path',lambda:layout(raw.replace(("&& '"+CONTROL+"'").encode(),("&& '"+CONTROL.replace('DEV-09','DEV-08')+"'").encode()),entries))
 missing=dict(entries);missing.pop(PROGRAMS[1]);reject('missing-source-program',lambda:layout(raw,missing))
 reject('changed-control-workflow',lambda:equal_pins(raw,raw+b'\n',raw,pins[WORKFLOW]))
 reject('changed-executed-workflow',lambda:equal_pins(raw,raw,raw+b'\n',pins[WORKFLOW]))
 reject('wrong-frozen-workflow-pin',lambda:equal_pins(raw,raw,raw,'0'*64))
 return dict(status='DEV09_INT03_METADATA_CHECK_PASSED',source=source,tree=git(repo,'rev-parse',source+'^{tree}').decode().strip(),workflow_sha256=sha(raw),source_workflow_pin=pins[WORKFLOW],programs={p:dict(git_mode=entries[p][0],git_type=entries[p][1],git_blob=entries[p][2],sha256=sha(git(repo,'show',source+':'+p)))for p in PROGRAMS},push_control_path=CONTROL,env_push_control_path=CONTROL,byte_agreement='Source / modeled Control / modeled executed workflow / source-defined pin equal',actual_C9='NOT_CREATED_NOT_FROZEN',negative_metadata_checks=rejected,test_bodies_executed=False,native_product_full_ci='NOT_RUN',previous_native_module_subject='4cfe01624953fc54ece4f8b19a0123531ecd60fd')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--source',required=True);a=p.parse_args();print(json.dumps(main(a.repo.resolve(),a.source),indent=2))
