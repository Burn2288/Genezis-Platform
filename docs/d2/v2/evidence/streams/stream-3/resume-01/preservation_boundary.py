"""Source-based preservation scope; mutable packaging is owned by chief."""
import re,subprocess
BASE='7000614147ee37b1b3ea297880a5f8a4b232acf3'
PINS=['AGENTS.md','docs/auditor/OWNER_DIRECTIVES/2026-11-29_D2-RESUME-01.txt','docs/auditor/OWNER_DIRECTIVES/2026-11-28_NO_SUBAGENTS.md','CURRENT_D2R1_TASK.md','docs/d2/v2/CURRENT_D2R1_TASK.md']
EXCLUSIONS=[{'path':p,'reason':'Chief-owned packaging metadata legitimately changes with integration; byte equality to initial base is not a product invariant. Verify at actual delivery using chief manifest/applicability checkers, not an obsolete source cut.','owner':'chief','verification':'docs/d2/v2/evidence/chief/check_delivery_manifest.py + check_delivery_applicability.py','verification_status':'DEFERRED_TO_CHIEF_ACTUAL_DELIVERY_NOT_CLAIMED_PASS'}for p in ['docs/d2/v2/MANIFEST.json','docs/d2/v2/MACHINE_READABLE_INDEX.json']]
def baseline(path):return subprocess.check_output(['git','show',BASE+':'+path])
def finite_columns(data):
 result={}
 for table,body in re.findall(r'CREATE TABLE ([\w.]+)\s*\((.*?)\n\s*\);',data.decode(),re.S):
  for line in body.splitlines():
   m=re.match(r'\s*(\w+)\s+timestamptz\b(.*)',line)
   if m and re.search(r'isfinite\(\s*'+re.escape(m[1])+r'\s*\)',m[2]):result[(table,m[1])]='NOT NULL'in m[2]
 return result
def evaluate(read):
 checks=[{'check':'pinned owner/task bytes '+p,'valid':read(p)==baseline(p)}for p in PINS]
 p='docs/d2/v2/OP_STORAGE.md';old=finite_columns(baseline(p));current=finite_columns(read(p))
 checks.append({'check':'source identifies 39 prior finite timestamp columns','valid':len(old)==39})
 for key,nonnull in sorted(old.items()):checks.append({'check':'preserve finite timestamp and nullability '+'.'.join(key),'valid':key in current and current[key]==nonnull})
 return checks,list(EXCLUSIONS)
