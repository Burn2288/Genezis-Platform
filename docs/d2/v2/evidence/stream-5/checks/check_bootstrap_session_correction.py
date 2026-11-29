"""Source-pinned bounded proof of the restricted bootstrap Session QA correction.
No ordinary ACTIVE authentication or binding activation is implemented/executed.
"""
import argparse,ast,copy,csv,datetime,hashlib,json,runpy,subprocess,sys,tempfile
from pathlib import Path
BASELINE='55d88d7659164e10955c19996bde43bcef694df4'
X1='fde19bb45007a91afefead3e53cd10fddaa49a4c'
CHECKER='evidence/stream-5/checks/check_resume_native_witnesses.py'
SELF='evidence/stream-5/checks/check_bootstrap_session_correction.py'
FIXTURE='evidence/stream-4/resume-01/FINITE_CASES.json'
def sha(value):return hashlib.sha256(value).hexdigest()
def function(data):
 tree=ast.parse(data);return next(n for n in ast.walk(tree)if isinstance(n,ast.FunctionDef)and n.name=='session_current')
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--repo-root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();root=a.root.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(a.repo_root),*args])
 assert git('rev-parse',a.source_sha).decode().strip()==a.source_sha
 old=git('show',X1+':docs/d2/v2/'+CHECKER);assert old==git('show',BASELINE+':docs/d2/v2/'+CHECKER)
 current=(root/CHECKER).read_bytes();assert current==git('show',a.source_sha+':docs/d2/v2/'+CHECKER)
 previous=function(old);corrected=function(current);changed=copy.deepcopy(previous)
 state_nodes=[n for n in ast.walk(changed)if isinstance(n,ast.Compare)and isinstance(n.left,ast.Subscript)and ast.unparse(n.left)=="value['state']"]
 assert len(state_nodes)==1 and state_nodes[0].comparators[0].value=='ACTIVE';state_nodes[0].comparators[0].value='BOOTSTRAP'
 assert ast.dump(changed)==ast.dump(corrected),'Every other purpose/authority/scope/epoch/time/refresh guard must be identical'
 world=json.loads((root/FIXTURE).read_bytes())['bootstrap_positive'];session=world['output_records'][3];identity=world['output_records'][0]
 def stamp(value):return datetime.datetime.fromisoformat(value.replace('Z','+00:00')).timestamp()
 def predicate(node):
  namespace=dict(world=world,session=session,identity=identity,stamp=stamp)
  exec(compile(ast.Module(body=[node],type_ignores=[]),CHECKER,'exec'),namespace);return namespace['session_current']
 before=predicate(previous);after=predicate(corrected);assert session['state']=='BOOTSTRAP'
 active=copy.deepcopy(session);active['state']='ACTIVE'
 assert not before(session,world['now'])and before(active,world['now'])
 assert after(session,world['now'])and not after(active,world['now'])
 controls=[{'id':'ACTUAL_BOOTSTRAP','expected':True,'observed':after(session,world['now'])},{'id':'ACTIVE_BEFORE_ST220','expected':False,'observed':after(active,world['now'])}]
 data=json.loads((root/'examples/RESUME_01_NATIVE_MODEL_INPUTS.json').read_bytes())
 for index,mutation in enumerate(data['session_semantic_negatives']):
  bad=copy.deepcopy(session);bad.update(mutation.get('fields',{}))
  if mutation.get('same_access_refresh'):bad['access_token_hash']=bad['refresh_token_hash']
  observed=after(bad,mutation.get('now',world['now']));assert not observed
  controls.append({'id':'EXISTING_SEMANTIC_DENIAL:'+str(index),'mutation':mutation,'expected':False,'observed':observed})
 for key,value in [('scope_kind','TENANT'),('tenant_id','tenant-synthetic'),('bootstrap_nomination_id','nomination-foreign')]:
  bad=copy.deepcopy(session);bad[key]=value;observed=after(bad,world['now']);assert not observed
  controls.append({'id':'STAGE_DENIAL:'+key,'mutation':{key:value},'expected':False,'observed':observed})
 # Reexecute only the actual affected native checker, never the 11-step runner.
 with tempfile.TemporaryDirectory(prefix='s5-bootstrap-proof-')as temporary:
  output=Path(temporary)/'native.json';saved=list(sys.argv)
  sys.argv=[str(root/CHECKER),'--root',str(root),'--source-sha',a.source_sha,'--fixtures',str(root/'examples/RESUME_01_NATIVE_MODEL_INPUTS.json'),'--output',str(output)]
  try:
   try:runpy.run_path(str(root/CHECKER),run_name='__main__')
   except SystemExit as code:assert code.code==0,code.code
  finally:sys.argv=saved
  actual=json.loads(output.read_bytes());assert len(actual['checks'])==62 and all(c['matched']for c in actual['checks'])and not actual['provenance']['failures']
  assert any(c['id']=='BOOTSTRAP_SESSION_ACTIVE_BEFORE_ST220_DENIED'and c['observed']is False for c in actual['checks'])
 transitions=list(csv.DictReader((root/'STATE_TRANSITIONS.csv').open()));bindings=[v for v in transitions if v['transition_id']in ['ST-183','ST-220']];assert len(bindings)==2
 assert next(v for v in bindings if v['transition_id']=='ST-183')['to_state']=='BOOTSTRAP'
 assert next(v for v in bindings if v['transition_id']=='ST-220')['from_state']=='BOOTSTRAP'
 assert next(v for v in bindings if v['transition_id']=='ST-220')['to_state']=='ACTIVE'
 changed_paths=git('diff','--name-only',BASELINE,a.source_sha).decode().splitlines();assert set(changed_paths)=={'docs/d2/v2/'+CHECKER,'docs/d2/v2/'+SELF},changed_paths
 pins={}
 for path in [CHECKER,SELF,FIXTURE,'examples/RESUME_01_NATIVE_MODEL_INPUTS.json','STATE_TRANSITIONS.csv','12_AUTH_PRIVACY.md','08_CONTRACTS.md','evidence/stream-4/resume-01/check_session_current.py']:
  data=(root/path).read_bytes();assert data==git('show',a.source_sha+':docs/d2/v2/'+path);pins[path]=sha(data)
  if path not in [CHECKER,SELF]:assert data==git('show',X1+':docs/d2/v2/'+path)
 norm=(root/'12_AUTH_PRIVACY.md').read_text().splitlines()[205];assert 'stored Session.state is BOOTSTRAP'in norm
 finding=json.loads(git('show',BASELINE+':docs/d2/v2/evidence/stream-5/RESUME_01_FINAL_USED_INPUTS.json'))['failed_input_finding']
 report={'status':'INPUTS_READY_FOR_X2','finding':'S5-X1-CURRENT-SESSION-STATE-01','source_sha':a.source_sha,'source_tree':git('rev-parse',a.source_sha+'^{tree}').decode().strip(),'historical_X1':X1,'historical_failure_delivery':BASELINE,'historical_false_conjunct':finding,'before_predicate':ast.unparse(previous),'after_predicate':ast.unparse(corrected),'only_predicate_change':"state == 'ACTIVE' -> state == 'BOOTSTRAP'",'all_other_predicate_guards_ast_identical':True,'before_after_counterexample':{'stored_BOOTSTRAP':{'before':False,'after':True},'substituted_ACTIVE_before_ST220':{'before':True,'after':False}},'bounded_controls':controls,'actual_affected_checker':actual,'transition_bindings':bindings,'normative_quote':norm,'input_sha256':pins,'only_changed_source_paths':changed_paths,'historical_X1_reports_unchanged':True,'scope':'Restricted bootstrap predicate only. No ordinary ACTIVE auth changed; no binding activation simulated. Schemas, peer fixtures and all other existing inputs unchanged.','global_11_steps':'NOT_RUN_PENDING_CHIEF_X2','runtime':'NOT_RUN'}
 a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps({'status':report['status'],'bounded_controls':len(controls),'actual_native_checks':len(actual['checks']),'mismatches':0,'source_sha':a.source_sha}))
if __name__=='__main__':main()
