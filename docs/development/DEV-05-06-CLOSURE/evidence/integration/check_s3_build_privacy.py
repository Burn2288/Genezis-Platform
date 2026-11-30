"""Non-disclosing witness: detect source fixture literals echoed in S3 build logs.

No fixture/resolved value or value hash is emitted. Exit1 means publication hold.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True)
p.add_argument('--candidate',required=True)
a=p.parse_args()
def git(*args):return subprocess.check_output(['git','-C',str(a.repo.resolve()),*args])
sha=git('rev-parse',a.candidate+'^{commit}').decode().strip()
prefix='docs/development/DEV-05-06-CLOSURE/evidence/contract-checks/'
source_path=prefix+'src/main.rs';log_path=prefix+'results/docker-build.stderr'
source=git('show',sha+':'+source_path).decode()
known={}
for ordinal,literal in enumerate(re.findall(r'\.expose\(\|v\|\s*v\s*==\s*"((?:\\.|[^"\\])*)"',source)):
 try:value=json.loads('"'+literal+'"').encode()
 except ValueError:continue
 if value:known.setdefault(value,[]).append(ordinal)
from check_candidate import Git
objects=Git(a.repo.resolve());entries=objects.tree(sha)
if log_path not in entries:
 from s3_privacy_review import verify_redaction
 review=verify_redaction(objects,entries,prefix,set(known))
 print(json.dumps({'status':'CLOSURE-S5-PRIVACY-01_CLOSED','candidate':sha,'review':review,
                   'fixture_values_emitted':False,'value_hashes_computed_or_emitted':False,
                   'product_runtime_defect_claimed':False,'audit_verdict_granted':False,'merge_allowed':False},indent=2))
 raise SystemExit(0)
log=git('show',sha+':'+log_path)
found=[]
for value,ordinals in known.items():
 if value in log:
  offset=log.index(value);line=log[:offset].count(b'\n')+1
  raw_line=log.splitlines()[line-1]
  found.append({'source_comparison_ordinals':ordinals,'literal_length_bytes':len(value),
                'log_line':line,'byte_offset':offset,'occurrences':log.count(value),
                'docker_build_RUN_echo':b'RUN ' in raw_line,'contains_provisioning_printf':b'printf' in raw_line})
print(json.dumps({'status':'EVIDENCE_PUBLICATION_HOLD' if found else 'NO_KNOWN_SOURCE_LITERAL_MATCH',
 'candidate':sha,'source_path':source_path,'artifact':log_path,'matches':found,
 'resolved_values_emitted':False,'fixture_values_emitted':False,'value_hashes_computed_or_emitted':False,
 'product_runtime_defect_claimed':False,'audit_verdict_granted':False,'merge_allowed':False},indent=2))
raise SystemExit(bool(found))
