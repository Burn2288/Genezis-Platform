"""Truthful DEV09 proposed binding; external Chief freeze remains separate."""
import sys;sys.dont_write_bytecode=True
import argparse,copy,json
from collections import Counter
from pathlib import Path
from dev09_common import *
from dev09_inventory import cases,full_paths,parse_inventory
from dev09_dev08_adapter import propose as old_propose,receipt
from dev09_native_selfcheck import NAMES as NATIVE_TAMPER_NAMES
from dev09_native_facts import cases as native_cases
from dev09_selfcheck import NAMES as PACKAGE_TAMPER_NAMES

def expand(counter):return list(Counter(counter).elements())
def check_inventories(inv,source,tree):
 assert inv['source']==source and inv['tree']==tree and inv['test_bodies_executed']is False
 assert set(inv['profiles'])=={'default','feature','module','native'}
 for name,profile in inv['profiles'].items():
  assert type(profile['build_exit'])is int and profile['build_exit']==0 and profile['executables']
  total=Counter();ignored=Counter()
  for exe in profile['executables']:
   assert re.fullmatch('[0-9a-f]{64}',exe['binary_sha256'])
   assert len(exe['listings'])==2
   for row,flag in zip(exe['listings'],[False,True]):
    assert row['ignored_only']is flag and type(row['actual_exit'])is int and row['actual_exit']==0
    parsed=parse_inventory(row['stdout'].encode())if row['stdout'].strip()else{}
    assert row['counter']==parsed
    (ignored if flag else total).update(parsed)
  assert dict(total)==profile['counter']and dict(ignored)==profile['ignored_counter']and not(ignored-total)
  for counter in [profile['counter'],profile['ignored_counter']]:assert all(type(k)is str and k and type(v)is int and v>0 for k,v in counter.items())
  argv=profile['build_argv'];assert '--locked'in argv and '--no-run'in argv and '--message-format=json'in argv
 assert inv['profiles']['native']['counter']=={'dev09_dispatch_real':1}and inv['profiles']['native']['ignored_counter']=={'dev09_dispatch_real':1}

 assert any(n.startswith('command_dispatch::')for n in inv['profiles']['module']['counter'])
 assert not any(n.startswith('command_dispatch::')for n in inv['profiles']['module']['ignored_counter'])

def freeze_status(value):
 value=copy.deepcopy(value);value['status']='FROZEN_FOR_SINGLE_QUALIFICATION'
 if 'regression_binding'in value:value['regression_binding']=freeze_status(value['regression_binding'])
 return value

def propose(repo,source,inventories):
 tree=source_tree(repo,source);b=baseline(repo);check_inventories(inventories,source,tree)
 d=inventories['profiles']['default'];f=inventories['profiles']['feature']
 assert not(Counter(b['ordinary_counter'])-(Counter(f['counter'])-Counter(f['ignored_counter'])))
 old,proof=old_propose(repo,source,expand(d['counter']),expand(f['counter']),expand(d['ignored_counter']),expand(f['ignored_counter']))
 return dict(status='PROPOSED_NOT_FROZEN',source=source,tree=tree,h8=H8,d2_tree=D2,adapter_receipt=proof,regression_binding=old,old_program_sha256=b['program_sha256'],new_program_sha256=source_pins(repo,source),retained_ordinary_counter=b['ordinary_counter'],retained_isolated_counter=b['isolated_counter'],retained_tamper_names=b['dev08_tamper_names'],dev09_native_tamper_names=list(NATIVE_TAMPER_NAMES),package_tamper_names=list(PACKAGE_TAMPER_NAMES),case_ids=[c['id']for c in cases(repo)],native_case_ids=[c['id']for c in native_cases(repo)],requirement_ids=['DEV09-'+g for g in 'ABCDEFGHIJKLMNOPQR'],artifact_paths=full_paths(repo,old['artifact_paths']),inventories=inventories,production_ready=False,achieved_level='NONE')

def validate_binding(repo,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'and binding['production_ready']is False and binding['achieved_level']=='NONE'
 expected=freeze_status(propose(repo,binding['source'],binding['inventories']))
 assert binding==expected,'BINDING_MISMATCH'
 return binding
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','inventories','output']:p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--source',required=True);a=p.parse_args();v=propose(a.repo.resolve(),a.source,json.loads(a.inventories.read_bytes()));assert not a.output.exists();a.output.write_text(json.dumps(v,indent=2)+'\n')
