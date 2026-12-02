"""Bounded S5-X-NEGATIVE-ANNOTATION-01 proof; never runs the global plan.

Use --apply only to replace the four authorized negative objects. The baseline
is immutable Git history. Every former annotation is isolated on its positive
base; original compound objects (including annotations) remain in this report.
"""
import argparse, ast, copy, datetime, hashlib, json, re, runpy, subprocess, sys, tempfile
from pathlib import Path
from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT202012

BASELINE='825caca7f1e630fcd96e72e18456464da70e3c78'
X='9c89d83d7708ea303274be99ff2c93da91119c8c'
PREFIX='docs/d2/v2/'
FIXTURE='examples/RESUME_01_INTERNAL_INPUTS.json'
GENERATOR='evidence/stream-5/checks/generate_field_controls.py'
TARGETS={57:'IP-jit-grant.write.v1',78:'IP-bootstrap-nomination.write.v1'}

def sha(data):return hashlib.sha256(data).hexdigest()
def canonical(value):return json.dumps(value,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
def flat(errors):
 for error in errors:
  yield error
  yield from flat(error.context)
def ptr(parts):return ''.join('/'+str(k).replace('~','~0').replace('/','~1')for k in parts)
def details(errors):
 return [{'pointer':ptr(e.absolute_path),'schema_pointer':ptr(e.absolute_schema_path),'keyword':e.validator,'constraint':e.validator_value,'message':e.message}for e in flat(errors)]
def matches(errors,mutation):
 target=mutation['pointer'];parent,_,leaf=target.rpartition('/');leaf=leaf.replace('~1','/').replace('~0','~')
 found=[]
 for error in flat(errors):
  location=ptr(error.absolute_path);op=mutation['operation']
  if op=='remove'and error.validator=='required'and leaf in error.validator_value and location==parent:found.append(error)
  elif op=='add'and error.validator=='additionalProperties'and location==parent and repr(leaf)in error.message:found.append(error)
  elif op=='replace'and error.validator in ['type','enum','const','pattern','format','minimum','maximum','minLength','maxLength','anyOf','oneOf']and(location==target or location.startswith(target+'/')):found.append(error)
 return found
def isolate(positive,negative,mutation):
 parts=[k.replace('~1','/').replace('~0','~')for k in mutation['pointer'].split('/')[1:]]
 value=copy.deepcopy(positive);dest=value;src=negative;before=positive
 for key in parts[:-1]:dest=dest[key];src=src[key];before=before[key]
 leaf=parts[-1];op=mutation['operation']
 old={'present':leaf in before,'value':before.get(leaf)};new={'present':leaf in src,'value':src.get(leaf)}
 if op=='remove':del dest[leaf]
 else:dest[leaf]=copy.deepcopy(src[leaf])
 return value,old,new

def main():
 parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--root',type=Path,required=True);parser.add_argument('--report',type=Path,required=True);parser.add_argument('--apply',action='store_true');args=parser.parse_args()
 root=args.root.resolve();repo=root.parents[2]
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 oldbytes=git('show',BASELINE+':'+PREFIX+FIXTURE);old=json.loads(oldbytes)
 assert oldbytes==git('show',X+':'+PREFIX+FIXTURE)
 current_path=root/FIXTURE;current=json.loads(current_path.read_bytes())
 checker=FormatChecker()
 @checker.checks('date-time')
 def timestamp(v):
  if not isinstance(v,str):return True
  if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z',v):return False
  try:datetime.datetime.fromisoformat(v.replace('Z','+00:00'));return True
  except ValueError:return False
 resources=[];input_hashes={}
 for file in sorted((root/'schemas').rglob('*.json')):
  data=file.read_bytes();schema=json.loads(data);resource=Resource.from_contents(schema,default_specification=DRAFT202012)
  for name in [file.name,'schemas/'+file.name,schema.get('$id',file.name)]:resources.append((name,resource))
  input_hashes[str(file.relative_to(root))]=sha(data)
 catalog=root/'EVENT_CATALOG.json';resource=Resource.from_contents(json.loads(catalog.read_bytes()),default_specification=DRAFT202012)
 resources.extend((name,resource)for name in ['../EVENT_CATALOG.json','EVENT_CATALOG.json']);registry=Registry().with_resources(resources)
 protocol_path=root/'INTERNAL_PROTOCOLS.json';protocols={row['protocol_id']:row for row in json.loads(protocol_path.read_bytes())['protocols']}
 # Execute exactly the generator's changes() body without its CLI/generation side effects.
 tree=ast.parse((root/GENERATOR).read_bytes());node=next(n for n in ast.walk(tree)if isinstance(n,ast.FunctionDef)and n.name=='changes')
 namespace={'copy':copy};exec(compile(ast.Module(body=[node],type_ignores=[]),GENERATOR,'exec'),namespace);changes=namespace['changes']
 groups=[];unsupported=[];expected=copy.deepcopy(old)
 for index,pid in TARGETS.items():
  assert old['vectors'][index]['procedure_id']==pid
  for part in ['request','result']:
   row=old['vectors'][index];positive=row[part];original=row['negative_'+part];ref=protocols[pid][part+'_schema'];validator=Draft202012Validator({'$ref':ref},registry=registry,format_checker=checker)
   assert validator.is_valid(positive)
   compound=list(validator.iter_errors(original['value']));assert compound
   audits=[]
   for mutation in original['mutations']:
    isolated,before,after=isolate(positive,original['value'],mutation);errors=list(validator.iter_errors(isolated));matching=matches(compound,mutation);single_matches=matches(errors,mutation)
    record={'original_annotation':mutation,'before':before,'after':after,'isolated_instance_sha256':sha(canonical(isolated)),'isolated_schema_valid':not errors,'isolated_actual_errors':details(errors),'compound_matching_errors':details(matching),'isolated_matching_errors':details(single_matches),'classification':'independently_proven_schema_violation'if single_matches and matching else 'incidental_schema_valid_difference'if not errors else 'isolated_rejection_not_proven_as_compound_cause'}
    audits.append(record)
    if not matching:unsupported.append({'protocol_id':pid,'part':part,'mutation':mutation})
   resolved=registry.resolver().lookup(ref);required=resolved.contents['required'];removed=required[0];negative=copy.deepcopy(positive);del negative[removed]
   mutation=changes(positive,negative,validator);assert len(mutation)==1 and mutation[0]['operation']=='remove'and mutation[0]['expectedValidator']=='required'
   errors=list(validator.iter_errors(negative));assert matches(errors,mutation[0])
   corrected={'value':negative,'mutations':mutation,'expectedSchemaValid':False}
   expected['vectors'][index]['negative_'+part]=corrected
   # A formerly unsupported incidental difference must now fail authoring, not silently disappear.
   valid_audit=next(a for a in audits if a['isolated_schema_valid'])
   incidental,_,_=isolate(positive,original['value'],valid_audit['original_annotation'])
   try:changes(positive,incidental,validator)
   except ValueError as error:guard=str(error)
   else:raise AssertionError('Generator accepted an incidental schema-valid denial claim')
   invalid_type=copy.deepcopy(positive);invalid_type['target_id']=[]
   proven_type=changes(positive,invalid_type,validator);assert proven_type==[{'operation':'replace','pointer':'/target_id','expectedValidator':'type'}]
   coupled=None
   if pid=='IP-bootstrap-nomination.write.v1'and part=='request':
    context=copy.deepcopy(positive);context['trusted_context']['scope']=copy.deepcopy(original['value']['trusted_context']['scope'])
    assert validator.is_valid(context)
    coupled={'pointer':'/trusted_context/scope','before':positive['trusted_context']['scope'],'after':context['trusted_context']['scope'],'schema_valid':True,'instance_sha256':sha(canonical(context)),'meaning':'Three coupled branch changes reject separately but the coherent scope replacement is valid; none is a compound denial cause'}
   groups.append({'proven_invalid_type_replacement':proven_type,'coupled_context_counterexample':coupled,'index':index,'procedure_id':pid,'part':part,'schema':ref,'positive_valid':True,'original_compound_negative':original,'original_compound_errors':details(compound),'original_diff_audit':audits,'new_negative':corrected,'new_actual_errors':details(errors),'new_matching_errors':details(matches(errors,mutation[0])),'generator_rejects_incidental_claim':guard})
 diagnostics=json.loads((root/'evidence/stream-5/RESUME_01_FINAL_SOURCE.base.json').read_bytes())['gaps']
 assert len(unsupported)==111
 def diagnostic_key(v):return (v['protocol_id'],v['part'],v['mutation']['operation'],v['mutation']['pointer'])
 assert sorted(map(diagnostic_key,unsupported))==sorted(map(diagnostic_key,diagnostics))
 if args.apply:
  assert current==old,'Refuse to overwrite pre-existing WIP'
  current_path.write_text(json.dumps(expected,indent=2)+'\n');current=json.loads(current_path.read_bytes())
 assert current==expected,'Only the four authorized negative objects may change'
 unaffected=[i for i in range(len(old['vectors']))if i not in TARGETS];assert len(unaffected)==100
 old_other=[old['vectors'][i]for i in unaffected];new_other=[current['vectors'][i]for i in unaffected];assert canonical(old_other)==canonical(new_other)
 old_positive=[{part:v[part]for part in ['request','result','error']}for v in old['vectors']];new_positive=[{part:v[part]for part in ['request','result','error']}for v in current['vectors']];assert canonical(old_positive)==canonical(new_positive)
 positive_count=0
 for row in current['vectors']:
  for part in ['request','result','error']:
   validator=Draft202012Validator({'$ref':protocols[row['procedure_id']][part+'_schema']},registry=registry,format_checker=checker)
   assert validator.is_valid(row[part]);positive_count+=1
 # No other pre-existing input changed, including field/native/target/history sets.
 changes_status=git('diff','--name-only',BASELINE,'--').decode().splitlines()
 allowed=[PREFIX+FIXTURE,PREFIX+GENERATOR,PREFIX+'evidence/stream-5/checks/check_negative_annotation_correction.py']
 assert not set(changes_status)-set(allowed),changes_status
 # Exercise the actual generator CLI in-process, using scratch output and no field selection.
 with tempfile.TemporaryDirectory(prefix='s5-negative-cli-')as temporary:
  scratch=Path(temporary);saved=list(sys.argv)
  sys.argv=[str(root/GENERATOR),'--root',str(root),'--matrix',str(root/'FIELD_ACCEPTANCE_MATRIX.csv'),'--output',str(scratch/'fields.json'),'--source-sha',git('rev-parse','HEAD').decode().strip(),'--field-id','INTERNAL_ONLY_NO_FIELD_REGENERATION','--internal-id',TARGETS[57],'--internal-id',TARGETS[78],'--internal-output',str(scratch/'internal.json'),'--report',str(scratch/'summary.json'),'--strict']
  try:
   try:runpy.run_path(str(root/GENERATOR),run_name='__main__')
   except SystemExit as exit_status:assert exit_status.code==0,exit_status.code
  finally:sys.argv=saved
  generated=json.loads((scratch/'internal.json').read_bytes());assert len(generated['vectors'])==2 and not generated['gaps']
  generator_cases=[]
  for row in generated['vectors']:
   original=next(r for r in current['vectors']if r['procedure_id']==row['procedure_id'])
   for part in ['request','result']:
    validator=Draft202012Validator({'$ref':protocols[row['procedure_id']][part+'_schema']},registry=registry,format_checker=checker)
    assert validator.is_valid(row[part])
    control=row['negative_'+part];minimal=copy.deepcopy(row[part]);del minimal['procedure_id']
    assert control['value']==minimal and control['mutations']==original['negative_'+part]['mutations'] and control['expectedSchemaValid']is False
    assert matches(list(validator.iter_errors(control['value'])),control['mutations'][0])
    assert not validator.is_valid(control['sourceCompoundNegative']['value'])
    generator_cases.append({'procedure_id':row['procedure_id'],'part':part,'positive_sha256':sha(canonical(row[part])),'frozen_positive_sha256':sha(canonical(original[part])),'meaning':'Published S3 positive and frozen positive are validated separately; frozen positives are never regenerated','minimal_negative_proven':True,'published_compound_still_rejected':True})
  generator_summary=json.loads((scratch/'summary.json').read_bytes());assert generator_summary['fields']==0
 for relative in ['FIELD_ACCEPTANCE_MATRIX.csv','DATA_DICTIONARY.csv','evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json','evidence/streams/stream-3/R1_INTERNAL_VECTORS.json','evidence/stream-5/checks/field_positive_contexts.py']:
  input_hashes[relative]=sha((root/relative).read_bytes())
 for file in [current_path,root/GENERATOR,Path(__file__).resolve(),catalog,protocol_path,root/'evidence/stream-5/RESUME_01_FINAL_SOURCE.base.json']:
  input_hashes[str(file.relative_to(root))]=sha(file.read_bytes())
 source=git('rev-parse','HEAD').decode().strip();source_tree=git('rev-parse','HEAD^{tree}').decode().strip()
 report={'finding':'S5-X-NEGATIVE-ANNOTATION-01','status':'BOUNDED_CHECKS_PASSED_INPUTS_READY_FOR_X1','baseline_sha':BASELINE,'historical_X':X,'source_sha':source,'source_tree':source_tree,'source_worktree_matches_HEAD':not git('diff','HEAD','--',*allowed).strip(),'historical_failure_unchanged':True,'unsupported_claims_accounted':len(unsupported),'old_diff_audits':sum(len(g['original_diff_audit'])for g in groups),'all_positive_instances_valid':positive_count,'other_100_controls_canonical_sha256_before':sha(canonical(old_other)),'other_100_controls_canonical_sha256_after':sha(canonical(new_other)),'all_positive_canonical_sha256_before':sha(canonical(old_positive)),'all_positive_canonical_sha256_after':sha(canonical(new_positive)),'only_changed_preexisting_inputs':changes_status,'input_sha256':input_hashes,'groups':groups,'targeted_generator_cli':generator_summary,'targeted_generator_cases':generator_cases,'global_11_steps':'NOT_RUN_PENDING_CHIEF_X1','runtime':'NOT_RUN_DOCUMENT_SCHEMA_VALIDATION_ONLY'}
 args.report.write_text(json.dumps(report,indent=2)+'\n')
 print(json.dumps({k:report[k]for k in ['status','source_sha','source_worktree_matches_HEAD','unsupported_claims_accounted','old_diff_audits','all_positive_instances_valid']}))
if __name__=='__main__':main()
