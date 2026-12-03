"""Cheap actual subprocess wiring and adversarial receipt checks; not database qualification."""
import copy,json,subprocess,sys,tempfile
from pathlib import Path
from native_environment import AMBIENT_KEYS,run_child
from receipts import single_test,requirement_rows,inventories,artifact_hashes
code="import os; assert os.environ.get('DEV07_AMBIENT_CHALLENGE')=='present'; assert all(os.environ.get(k)=='UNTRUSTED_AMBIENT_VALUE' for k in "+repr(AMBIENT_KEYS)+"); assert os.environ.get('HOME')=='/inputs/untrusted-home'; print('CHILD_CHALLENGE_PRESENT true')"
r=run_child([sys.executable,'-c',code],'ambient');assert r.returncode==0 and r.stdout==b'CHILD_CHALLENGE_PRESENT true\n'
repo=Path(__file__).resolve().parents[4]
r=subprocess.run([sys.executable,str(Path(__file__).with_name('legacy_summary.py')),'--repo',str(repo),'--receipt',str(repo/'docs/development/DEV-05/CORRECTION-R1/evidence/final/RESULT.json')],capture_output=True)
assert r.returncode==0 and json.loads(r.stdout)['cli']==89
baseline=repo/'docs/development/DEV-06/evidence/final'
from collections import Counter
oldfiles=[baseline/'secrets/resolver.stdout.txt',baseline/'secrets/ttl.stdout.txt']+sorted((baseline/'startup/cases').glob('*/stdout.txt'))+sorted((baseline/'r2/cases').glob('*/stdout.txt'))
oldcounts=Counter(single_test(path.read_bytes())for path in oldfiles)
assert sum(oldcounts.values())==17 and len(oldcounts)==5
binding={'source':'a'*40,'tree':'b'*40,'requirements':{'X':{'group':'A','evidence':['log'],'expected':'ok','norm':'D2'}}}
row={'id':'X','source':'a'*40,'tree':'b'*40,'actual':'PASS','actual_exit':0,'group':'A','evidence':['log'],'expected':'ok','normative_source':'D2'}
requirement_rows([row],binding)
checks=[]
def reject(name,fn):
 try:fn()
 except (AssertionError,FileNotFoundError):checks.append(name)
 else:raise AssertionError('TAMPER_ACCEPTED:'+name)
reject('duplicate',lambda:requirement_rows([row,row],binding))
for field,value in [('source','c'*40),('tree','d'*40),('actual','FAIL'),('actual_exit',1),('evidence',['changed'])]:
 changed=dict(row);changed[field]=value;reject('wrong-'+field,lambda:requirement_rows([changed],binding))
for name,data in [('raw-failed',b'test x ... FAILED\ntest result: FAILED. 0 passed; 1 failed; 0 ignored;'),('forged-pass',b'test result: ok. 1 passed; 0 failed; 0 ignored;')]:reject(name,lambda:single_test(data))
assert single_test(b'test x ... observed\nok\ntest result: ok. 1 passed; 0 failed; 0 ignored;')=='x'
with tempfile.TemporaryDirectory()as tmp:
 root=Path(tmp);(root/'logs').mkdir();result={}
 for name in ('default-inventory','feature-inventory','default-ignored','feature-ignored'):
  (root/'logs'/(name+'.stdout.txt')).write_bytes(b'x: test\n');result[name.replace('-','_')]=['x']
 result['default_inventory']=['forged'];reject('wrong-count',lambda:inventories(root,result))
 result['default_inventory']=['x'];reject('missing-artifact',lambda:inventories(root,result))
 import hashlib
 digest=hashlib.sha256((root/'logs/default-inventory.stdout.txt').read_bytes()).hexdigest()
 artifact_hashes(root,{'logs/default-inventory.stdout.txt':digest})
 (root/'logs/default-inventory.stdout.txt').write_bytes(b'changed: test\n');reject('changed-artifact',lambda:artifact_hashes(root,{'logs/default-inventory.stdout.txt':digest}))
print(json.dumps({'status':'TARGETED_WIRING_AND_TAMPER_SELFCHECK_PASS','checks':checks,'legacy_import_fresh_process':True,'ambient_child_confirmed':True,'database_qualification':False,'preserved_actual_legacy_invocations':sum(oldcounts.values()),'preserved_actual_legacy_names':len(oldcounts)},sort_keys=True))
