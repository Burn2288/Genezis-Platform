"""Proposed external binding only; no automatic freeze or test execution."""
import argparse,json
from pathlib import Path
from dev09_common import *
from dev09_inventory import cases,full_paths,parse_inventory

def propose(repo,source,inventories):
 tree=source_tree(repo,source);b=baseline(repo)
 assert type(inventories)is dict and set(inventories)=={'default','feature','native'}
 for value in inventories.values():
  assert value['actual_exit']==0 and value['counter']and all(type(n)is int and n>0 for n in value['counter'].values())
  assert re.fullmatch('[0-9a-f]{64}',value['binary_sha256'])
  assert value['counter']==parse_inventory(value['stdout'].encode())
  assert type(value['argv'])is list and value['argv'][1:]==['--list','--format','terse']
 return dict(status='PROPOSED_NOT_FROZEN',source=source,tree=tree,h8=H8,d2_tree=D2,old_program_sha256=b['program_sha256'],new_program_sha256=source_pins(repo,source),retained_ordinary_counter=b['ordinary_counter'],retained_isolated_counter=b['isolated_counter'],retained_tamper_names=b['dev08_tamper_names'],case_ids=[c['id']for c in cases(repo)],requirement_ids=['DEV09-'+g for g in 'ABCDEFGHIJKLMNOPQR'],artifact_paths=full_paths(repo),inventories=inventories,semantic_adapter_status='NOT_IMPLEMENTED_PENDING_SEAMS',production_ready=False,achieved_level='NONE')

def validate_binding(repo,binding):
 assert binding['status']=='FROZEN_FOR_SINGLE_QUALIFICATION'
 expected=propose(repo,binding['source'],binding['inventories']);expected['status']=binding['status']
 assert binding==expected,'BINDING_MISMATCH'
 return binding
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','inventories','output']:p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--source',required=True);a=p.parse_args();v=propose(a.repo.resolve(),a.source,json.loads(a.inventories.read_bytes()));assert not a.output.exists();a.output.write_text(json.dumps(v,indent=2)+'\n')
