"""Exact historical vector/event/UX disposition only; no product or broad semantic execution."""
import argparse,copy,csv,hashlib,io,json,subprocess
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
P=argparse.ArgumentParser();P.add_argument('--root',type=Path,required=True);P.add_argument('--history',type=Path,required=True);P.add_argument('--repo',type=Path,required=True);P.add_argument('--output-dir',type=Path,required=True);a=P.parse_args()
SHA='fdaed342252a3ea2b382304b9e1ba84c1c9fbb54';OLD='7acb11f7b73805eaa06f368495461db70f12c4cb';UXOLD='2a81dbc0646182ad1cc8b0e25cb61e8d1942b041';used=set()
def git(sha,path):return subprocess.check_output(['git','-C',str(a.repo),'show',sha+':docs/d2/v2/'+path],stderr=subprocess.DEVNULL)
def current(path):used.add(path);return(a.root/path).read_bytes()
def jcurrent(path):return json.loads(current(path))
def digest(v):return hashlib.sha256(v if isinstance(v,bytes)else json.dumps(v,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def localref(ref):return 'schemas/'+ref.split('/schemas/',1)[1] if '/schemas/' in ref else ref
def definition(doc,pointer):
 for k in pointer.lstrip('/').split('/')if pointer else[]:doc=doc[k.replace('~1','/').replace('~0','~')]
 return doc
regs={}
def registry(root,sha=None):
 key=str(root)+str(sha)
 if key in regs:return regs[key]
 resources=[]
 for p in (a.root/'schemas').rglob('*.json'):
  path=str(p.relative_to(a.root))
  try:d=json.loads(git(sha,path))if sha else jcurrent(path)
  except subprocess.CalledProcessError:continue
  r=Resource.from_contents(d,default_specification=DRAFT202012)
  for name in [p.name,path,d.get('$id',p.name)]:resources.append((name,r))
 regs[key]=Registry().with_resources(resources);return regs[key]
def validate(ref,value,sha=None):
 path,_,pointer=ref.partition('#');doc=json.loads(git(sha,path))if sha else jcurrent(path);schema=definition(doc,pointer)
 errors=list(Draft202012Validator(schema,registry=registry(a.root,sha),format_checker=FormatChecker()).iter_errors(value))
 return {'valid':not errors,'errors':[{'instance_pointer':'/'+('/'.join(map(str,e.absolute_path))),'message':e.message}for e in errors]}
def diff(x,y,p=''):
 if type(x)!=type(y):return[p or'/']
 if isinstance(x,dict):return[p+'/'+k for k in sorted(set(x)^set(y))]+sum([diff(x[k],y[k],p+'/'+k)for k in sorted(set(x)&set(y))],[])
 if isinstance(x,list):return[p]if len(x)!=len(y)else sum([diff(q,z,p+'/'+str(i))for i,(q,z)in enumerate(zip(x,y))],[])
 return[]if x==y else[p or'/']
oldreport=json.loads((a.history/'CURRENT_SOURCE_VECTOR_VALIDATION.json').read_text());bad=[(i,x)for i,x in enumerate(oldreport['checks'])if not x['matched']];maps=[('R1_BRANCH_VECTORS.json',10),('R1_FINAL_CHIEF_VECTORS.json',6),('R1_FINAL_CHIEF_VECTORS.json',8)]+[('R1_FINAL_CHIEF_VECTORS.json',i)for i in range(10,22,2)]+[('R1_FOCUSED_VECTORS.json',4),('R1_FOCUSED_VECTORS.json',5)]
rows=[]
for (index,h),(file,pos)in zip(bad,maps):
 path='evidence/streams/stream-3/'+file;ob=git(OLD,path);nb=current(path);od=json.loads(ob)['vectors'][pos];oldkey={k:od.get(k)for k in ['operation_id','case','case_id','branch','type']if k in od};newrows=json.loads(nb)['vectors'];candidates=[(j,z)for j,z in enumerate(newrows)if all(z.get(k)==v for k,v in oldkey.items())];newpos,nd=candidates[0]if len(candidates)==1 else(pos,newrows[pos])
 def value(row):return row.get('value',row.get('request',row.get('result')))
 ov,nv=value(od),value(nd);oldcheck=validate(h['schema'],ov,OLD);newold=validate(h['schema'],ov);newcheck=validate(h['schema'],nv)
 oldkey={k:od.get(k)for k in ['operation_id','case','case_id','branch','type']if k in od};newkey={k:nd.get(k)for k in oldkey}
 status='UNMAPPED'if oldkey!=newkey or len(candidates)!=1 else('FIXED_CURRENT_FIXTURE'if newcheck['valid']==nd['expected_schema_valid']else'STILL_FAILING')
 rows.append({'historical_check_index':index,'historical_label':h['label'],'exact_case_key':oldkey,'new_case_key':newkey,'fixture_path':path,'fixture_pointer':'/vectors/'+str(pos),'new_fixture_pointer':'/vectors/'+str(newpos),'exact_key_match_count':len(candidates),'old_source_sha':OLD,'new_source_sha':SHA,'schema_ref':h['schema'],'old_fixture_file_sha256':digest(ob),'new_fixture_file_sha256':digest(nb),'old_case_sha256':digest(od),'new_case_sha256':digest(nd),'old_value_sha256':digest(ov),'new_value_sha256':digest(nv),'same_value_bytes_canonical_json':digest(ov)==digest(nv),'expected_valid':nd['expected_schema_valid'],'old_case_old_schema':oldcheck,'old_case_new_schema':newold,'new_case_new_schema':newcheck,'changed_value_pointers':diff(ov,nv),'disposition':status})
assert len(rows)==11
source={'scope':'EXACT_11_HISTORICAL_SOURCE_VECTOR_DISPOSITIONS_FINITE_SCHEMA_ONLY','source_sha':SHA,'historical_report_sha256':digest((a.history/'CURRENT_SOURCE_VECTOR_VALIDATION.json').read_bytes()),'rows':rows,'counts':{s:sum(x['disposition']==s for x in rows)for s in sorted({x['disposition']for x in rows})},'runtime':'NOT_RUN','independent_pass':False}
# Exact 23 stale request/result snapshots, joined by operation+definition, not aggregate equality counts.
uold=json.loads((a.history/'UX_COVERAGE_REVIEW_RESULT.json').read_text());uxold={x['operation_id']:x for x in csv.DictReader(io.StringIO(git(UXOLD,'UX_ACTIONS.csv').decode()))};uxnew={x['operation_id']:x for x in csv.DictReader(io.StringIO(current('UX_ACTIONS.csv').decode()))};catalog={x['id']:x for x in jcurrent('COMMAND_CATALOG.json')['operations']};uxrows=[]
for h in uold['request_result_comparisons']:
 if h['equal_to_actual_canonical_definition']:continue
 op,kind=h['operation_id'],h['kind'];oldref=uxold[op][kind+'_schema'];oldcanonical=definition(json.loads(git(OLD,localref(oldref).split('#')[0])),oldref.partition('#')[2]);oldsnapshot=json.loads(uxold[op][kind+'_fields']);nr=uxnew.get(op);cr=catalog.get(op)
 row={'operation_id':op,'definition':kind,'old_ux_source_sha':UXOLD,'old_canonical_source_sha':OLD,'new_source_sha':SHA,'old_schema_ref':oldref,'old_snapshot_sha256':digest(oldsnapshot),'old_canonical_sha256':digest(oldcanonical),'old_snapshot_equal_canonical':oldsnapshot==oldcanonical}
 if nr and cr:
  ref=cr[kind+'_schema'];newcanonical=definition(jcurrent(ref.split('#')[0]),ref.partition('#')[2]);snapshot=json.loads(nr[kind+'_fields']);row.update(new_schema_ref=ref,new_ux_schema_ref=nr[kind+'_schema'],new_snapshot_sha256=digest(snapshot),new_canonical_sha256=digest(newcanonical),new_snapshot_equal_canonical=snapshot==newcanonical,old_to_new_snapshot_changed_pointers=diff(oldsnapshot,snapshot),new_ref_equal_catalog=localref(nr[kind+'_schema'])==ref,new_ref_source_pin=nr[kind+'_schema'].split('/blob/')[1].split('/')[0] if '/blob/'in nr[kind+'_schema']else SHA,new_ref_pinned_bytes_equal_integrated=(git(nr[kind+'_schema'].split('/blob/')[1].split('/')[0],localref(nr[kind+'_schema']).split('#')[0])==current(ref.split('#')[0]))if '/blob/'in nr[kind+'_schema']else True,disposition='FIXED_CURRENT_SNAPSHOT'if snapshot==newcanonical and localref(nr[kind+'_schema'])==ref else'STILL_FAILING')
 else:row['disposition']='UNMAPPED'
 uxrows.append(row)
assert len(uxrows)==23
ux={'scope':'EXACT_23_HISTORICAL_STALE_UX_SCHEMA_SNAPSHOTS_NOT_JOURNEY_SEMANTICS','source_sha':SHA,'historical_report_sha256':digest((a.history/'UX_COVERAGE_REVIEW_RESULT.json').read_bytes()),'rows':uxrows,'counts':{s:sum(x['disposition']==s for x in uxrows)for s in sorted({x['disposition']for x in uxrows})},'runtime':'NOT_RUN','independent_pass':False}
# Exact historical ST215/event duplicate: validate the old generated event and the new finite witness.
events=jcurrent('EVENT_CATALOG.json')['events'];by={x['event_id']:x for x in events};trans=list(csv.DictReader(io.StringIO(current('STATE_TRANSITIONS.csv').decode())));tr=next(x for x in trans if x['transition_id']=='ST-215');historic_event_report=json.loads((a.history/'EVENT_SCHEMA_VALIDATION.json').read_text());expected_fixture_hash=historic_event_report['fixture_sha256'];historical_fixture_path=a.history.parent.parent/'examples/EVENT_CONTROLS.json'
assert digest(historical_fixture_path.read_bytes())==expected_fixture_hash,'Historical event fixture hash differs from pinned report'
histfixture=json.loads(historical_fixture_path.read_text())
hv=next(v for v in histfixture['vectors']if v['id']=='ST-215:event_target');entry=by[tr['event_id']];errors=list(Draft202012Validator(entry['schema'],registry=registry(a.root),format_checker=FormatChecker()).iter_errors(hv['value']));duplicates=[i for i,x in enumerate(events)if x['event_id']=='ModerationWindowActive.v1'];ev={'scope':'EXACT_HISTORICAL_ST215_MISMATCH_AND_DUPLICATE_DISPOSITIONS','old_source_sha':OLD,'new_source_sha':SHA,'historical_fixture_sha256':expected_fixture_hash,'historical_fixture_path':str(historical_fixture_path),'rows':[{'historical_key':'ST-215:event_target','event_id':tr['event_id'],'schema_ref':'EVENT_CATALOG.json#/events/'+str(events.index(entry))+'/schema','historical_previous_state':hv['value']['payload']['previous_state'],'new_previous_state_enum':entry['schema']['properties']['payload']['properties']['previous_state']['enum'],'old_fixture_new_schema_valid':not errors,'new_errors':[e.message for e in errors],'disposition':'FIXED_CURRENT_SCHEMA'if not errors else'STILL_FAILING'},{'historical_key':'DUPLICATE_EVENT_ID:ModerationWindowActive.v1','event_indices':duplicates,'entry_sha256':[digest(events[i])for i in duplicates],'disposition':'STILL_FAILING'if len(duplicates)>1 else'FIXED_UNIQUE_ID'}],'runtime':'NOT_RUN','independent_pass':False}
old_event_bytes=git(OLD,'EVENT_CATALOG.json');old_events=json.loads(old_event_bytes)['events'];old_indices=[i for i,x in enumerate(old_events) if x['event_id']=='ModerationWindowActive.v1']
ev['historical_report_sha256']=digest((a.history/'EVENT_SCHEMA_VALIDATION.json').read_bytes());ev['old_event_catalog_sha256']=digest(old_event_bytes);ev['new_event_catalog_sha256']=digest(current('EVENT_CATALOG.json'))
ev['rows'][0]['historical_diagnostics']=historic_event_report['mismatches'];ev['rows'][0]['old_selected_schema_ref']='EVENT_CATALOG.json#/events/'+str(old_indices[-1])+'/schema';ev['rows'][0]['old_selected_previous_state_enum']=old_events[old_indices[-1]]['schema']['properties']['payload']['properties']['previous_state']['enum']
ev['rows'][1]['old_event_indices']=old_indices;ev['rows'][1]['old_entry_sha256']=[digest(old_events[i])for i in old_indices]
manifest=jcurrent('SOURCE_MANIFEST.json');mm={x['path']:x for x in manifest['files']};provenance=[]
for path in sorted(used-{'SOURCE_MANIFEST.json'}):
 b=(a.root/path).read_bytes();rec=mm.get(path);provenance.append({'path':path,'sha256':digest(b),'manifest_match':bool(rec and rec['sha256']==digest(b)),'git_bytes_equal':b==git(SHA,path)})
for name,out in [('M1_SOURCE_VECTOR_DISPOSITION.json',source),('M1_UX_SNAPSHOT_DISPOSITION.json',ux),('M1_EVENT_DISPOSITION.json',ev)]:
 out['provenance_file']='M1_DISPOSITION_SOURCE_PROVENANCE.json';(a.output_dir/name).write_text(json.dumps(out,indent=2)+'\n')
(a.output_dir/'M1_DISPOSITION_SOURCE_PROVENANCE.json').write_text(json.dumps({'source_sha':SHA,'manifest_entry_count':len(mm),'checked_files':provenance,'failures':[x for x in provenance if not x['manifest_match']or not x['git_bytes_equal']],'runtime':'NOT_RUN'},indent=2)+'\n')
# Optional final wrapper report contributes only exact extra-case provenance, not new semantics.
current_report=a.output_dir/'M1_CURRENT_SOURCE_VECTOR_VALIDATION.json'
if current_report.exists():
 report=json.loads(current_report.read_text());assert report['source_sha']==SHA
 historical_labels={x['historical_label']for x in rows};bad={x['label']:x for x in report['checks']if not x['matched']and x['label']not in historical_labels};additional=[]
 for path in sorted(a.root.glob('evidence/**/R1_*VECTORS.json')):
  for i,row in enumerate(json.loads(path.read_text()).get('vectors',[])):
   label=row.get('case_id','unnamed')
   if 'operation_id'in row:label=row['operation_id']+(':'+row.get('branch','')if'request'in row or'result'in row else'')+':'+row.get('case','')
   if label not in bad:continue
   value=row.get('value',row.get('request',row.get('result')))
   additional.append({'source_sha':SHA,'label':label,'fixture_path':str(path.relative_to(a.root)),'fixture_pointer':'/vectors/'+str(i),'fixture_file_sha256':digest(path.read_bytes()),'canonical_value_sha256':digest(value),'case':row,'schema_ref':bad[label]['schema'],'diagnostics':bad[label]['diagnostics'],'disposition':'ADDITIONAL_CURRENT_PUBLISHED_CASE_EXPECTATION_MISMATCH'})
 assert len(additional)==len(bad),'Every extra current mismatch requires one exact case key'
 (a.output_dir/'M1_ADDITIONAL_SOURCE_VECTOR_MISMATCHES.json').write_text(json.dumps({'scope':'ADDITIONAL_CURRENT_CASE_MISMATCHES_NOT_UNIQUE_BEHAVIORS','rows':additional,'unique_value_hashes':len({x['canonical_value_sha256']for x in additional}),'runtime':'NOT_RUN','semantic_investigation':'OUT_OF_SCOPE'},indent=2)+'\n')
print(json.dumps({'source_vector':source['counts'],'ux':ux['counts'],'events':[(x['historical_key'],x['disposition'])for x in ev['rows']],'provenance_failures':sum(not x['manifest_match']or not x['git_bytes_equal']for x in provenance)}))
