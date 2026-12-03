"""Full-package metadata corruption gate after one actual semantic validation."""
import sys;sys.dont_write_bytecode=True
import json,shutil,tempfile
from pathlib import Path
from reporting import require,encoded,digest
NAMES=('source','tree','missing','extra','hash','counter-subject','requirement-missing','requirement-duplicate','boolean-exit','wrong-row-source','false-ready','binding-digest')
def receipt():return dict(status='DEV10_PACKAGE_METADATA_CONTROLS_VERIFIED',rejected=list(NAMES),product_bodies_reexecuted=False)
def check(output,binding,synthetic=False):
 from dev10_collect import metadata
 metadata(output,binding,synthetic);rejected=[]
 with tempfile.TemporaryDirectory(prefix='dev10-full-tamper-')as tmp:
  # Hard links are not used: a mutation must never alter original run bytes.
  copy=Path(tmp)/'copy';shutil.copytree(output,copy)
  for name in NAMES:
   result=copy/'RESULT.json';rows=copy/'REQUIREMENTS_RESULTS.json';saved=result.read_bytes();saved_rows=rows.read_bytes();extra=copy/'unlisted'
   try:
    r=json.loads(saved)
    if name in ('source','tree'):r[name]='0'*40
    elif name=='missing':rows.unlink()
    elif name=='extra':extra.write_bytes(b'extra')
    elif name=='hash':r['hashes']['REQUIREMENTS_RESULTS.json']='0'*64
    elif name=='counter-subject':r['steps'][0]['actual_exit']=True
    elif name=='false-ready':r['ready']=True
    elif name=='binding-digest':r['binding_sha256']='0'*64
    else:
     v=json.loads(saved_rows)
     if name=='requirement-missing':v.pop()
     elif name=='requirement-duplicate':v.append(v[0])
     elif name=='boolean-exit':v[0]['actual_exit']=False
     elif name=='wrong-row-source':v[0]['execution_source']='0'*40
     rows.write_bytes(encoded(v));r['hashes']['REQUIREMENTS_RESULTS.json']=digest(rows.read_bytes())
    result.write_bytes(encoded(r))
    try:metadata(copy,binding,synthetic)
    except (ValueError,KeyError,OSError):rejected.append(name)
    else:raise ValueError('CORRUPTION_ACCEPTED')
   finally:
    result.write_bytes(saved);rows.write_bytes(saved_rows)
    if extra.exists():extra.unlink()
 require(rejected==list(NAMES),'SELF_CHECK_INCOMPLETE');return receipt()
