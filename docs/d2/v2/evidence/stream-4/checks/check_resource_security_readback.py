"""Source-pinned documentary join observations; no product/SQL/provider execution."""
import argparse,json,subprocess
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);a=p.parse_args();r=a.source;ips=json.loads((r/'INTERNAL_PROTOCOLS.json').read_text())['protocols'];by={p['entity']:p for p in ips};c=json.loads((r/'COMMAND_CATALOG.json').read_text())['operations'];opby={x['id']:x for x in c};tr=json.loads((r/'evidence/streams/stream-3/PERSONAL_RESOURCE_ADMISSION_TRACES.json').read_text());obs={}
obs['logical_first_without_binding']=tr['first_resource']['app_binding_prerequisite'] is False and tr['first_resource']['initial_resource']['state']=='STAGED' and tr['first_resource']['initial_resource']['kind']=='UNVERIFIED_TELEGRAM'
obs['R2_no_new_owner_or_tenant']=all(tr['second_resource'][k]==0 for k in ['new_tenant_count','new_membership_count','new_capability_grant_count','OwnerTransfer_count'])
obs['R2_preserves_primary']=tr['second_resource']['community_before']['primary_resource_id']==tr['second_resource']['community_after']['primary_resource_id']
obs['candidate_has_no_binding_relation']=tr['first_resource']['T1_binding_resource'] is None
obs['secret_lane_isolated']=opby['CR-01.resource.control.verify.v1']['registry_descriptor']['dispatch_lane']=='SECRET_INTAKE'
obs['unknown_no_evidence']=tr['unknown_trace']['evidence'] is None and tr['unknown_trace']['binding_resource'] is None
for v in obs.values():assert v
provider=by['provider_binding'];roots=provider['coordinator']['root_commands'];assignment=next(x['assignment']for x in provider['writes']if x['field']=='audience');missing_bootstrap='CR-02.bootstrap.session.establish.v1' not in roots and 'active BotBinding'in assignment
bad_edges={e:by[e]['coordinator']['calls_writer'] for e in ['resource_control_attempt','resource_control_evidence'] if by[e]['coordinator']['calls_writer']!=by[e]['protocol_id']}
missing_genesis='fence=0' not in (r/'COLD_RESTORE.md').read_text() and 'RecoveryReadyAck'in (r/'OP_INTEGRATION.md').read_text()
assert missing_bootstrap and len(bad_edges)==2 and missing_genesis
print(json.dumps({'source_sha':'d8cd637367ebb8db611f03a4d026ace0c518b357','bounded_guards':obs,'open_source_joins':{'bootstrap_provider_binding':missing_bootstrap,'writer_edges':bad_edges,'cold_genesis_sync':missing_genesis},'claim':'OBSERVATIONS_REPRODUCED_NOT_FULL_CLOSURE','SQL':'NOT_RUN','provider':'NOT_RUN','crypto':'NOT_RUN','runtime':'NOT_RUN'},indent=2))
