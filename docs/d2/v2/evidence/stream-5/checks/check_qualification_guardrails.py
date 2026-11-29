import json,csv,subprocess,tempfile,pathlib,argparse,sys,runpy,types
p=argparse.ArgumentParser();p.add_argument('--root',type=pathlib.Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--field-fixtures',type=pathlib.Path);p.add_argument('--internal-fixtures',type=pathlib.Path);p.add_argument('--output',type=pathlib.Path);a=p.parse_args()
S=a.root;D=S;E=pathlib.Path(__file__).resolve().parent.parent;T=pathlib.Path(tempfile.mkdtemp(prefix='qualification-omission-'));F=a.field_fixtures or D/f'examples/QUALIFICATION_FIELD_VECTORS_{a.source_sha[:7]}.json';I=a.internal_fixtures or D/f'examples/QUALIFICATION_INTERNAL_VECTORS_{a.source_sha[:7]}.json';cmd=[sys.executable,str(E/'checks/check_document_conformance.py'),'--m1','--completeness-only','--strict','--root',str(S),'--source-sha',a.source_sha,'--source-manifest',str(S/'SOURCE_MANIFEST.json'),'--field-fixtures',str(F),'--internal-fixtures',str(I)];cases=[]
def run_probe(arguments):
 saved=sys.argv;sys.argv=arguments[1:]
 try:
  env=runpy.run_path(arguments[1]);code=env.get('exit_code',env.get('result',{}).get('exit_code',0))
 except SystemExit as error:code=int(error.code or 0)
 finally:sys.argv=saved
 return types.SimpleNamespace(returncode=code)
def probe(name,flag,value,kind):
 p=T/(name+'.json');p.write_text(json.dumps(value));o=T/(name+'-out.json');z=run_probe(cmd+[flag,str(p),'--output',str(o)]);d=json.load(o.open());ok=z.returncode!=0 and any(x['kind']==kind for x in d['gaps']+d['failures']);cases.append({'name':name,'expected_diagnostic':kind,'exit_code':z.returncode,'detected':ok,'diagnostics':d['gaps']+d['failures']})
f=json.load(F.open());probe('missing-field','--field-fixtures',f[1:],'MISSING_ACTUAL_FIELD_FIXTURE')
i=json.load(I.open());i['vectors']=i['vectors'][1:];probe('missing-internal-fixture','--internal-fixtures',i,'MISSING_ACTUAL_INTERNAL_FIXTURE')
s=json.load((S/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json').open());tid=s['transition_cases'][0]['transition_id'];s['transition_cases']=[r for r in s['transition_cases']if r['transition_id']!=tid];probe('missing-transition','--full-state-fixtures',s,'MISSING_ACTUAL_TRANSITION_FIXTURE')
for name,src,flag,kind in [('missing-ip-binding','IP_TRANSITION_BINDINGS.csv','--internal-bindings','MISSING_ACTUAL_INTERNAL_BINDING'),('missing-result-binding','TRANSITION_RESULT_TARGETS.csv','--result-bindings','MISSING_ACTUAL_RESULT_MAPPING')]:
 rows=list(csv.DictReader((S/src).open()));p=T/(name+'.csv');w=csv.DictWriter(p.open('w'),fieldnames=list(rows[0]));w.writeheader();w.writerows(rows[1:]);del w
 o=T/(name+'-out.json');z=run_probe(cmd+[flag,str(p),'--output',str(o)]);d=json.load(o.open());cases.append({'name':name,'expected_diagnostic':kind,'exit_code':z.returncode,'detected':z.returncode!=0 and any(x['kind']==kind for x in d['gaps']+d['failures']),'diagnostics':d['gaps']+d['failures']})
(a.output or E/f'QUALIFICATION_COMPLETENESS_GUARDRAILS_{a.source_sha[:7]}.json').write_text(json.dumps({'source_sha':a.source_sha,'runtime':'NOT_RUN','scope':'temporary document omissions only; immutable source unchanged','cases':cases,'all_detected':all(c['detected']for c in cases)},indent=2)+'\n');print([(x['name'],x['detected'])for x in cases])

raise SystemExit(not all(c['detected']for c in cases))
