"""Attributable compiler negatives against the actual compiled runtime rlib."""
import sys;sys.dont_write_bytecode=True
import json,subprocess,tempfile
from pathlib import Path
from dev09_common import ROOT,sha
PROBES=[('private-handler','private_handler.rs',None),('private-context','private_context.rs',None),('scoped-read','scoped_read_bypass.rs','query_unscoped'),('direct-send','direct_send_bypass.rs','direct_send')]

def check(stderr,method):
 messages=[]
 for line in stderr.splitlines():
  try:value=json.loads(line)
  except ValueError:continue
  if value.get('level')=='error'and value.get('code'):messages.append(value)
 codes={v['code']['code']for v in messages}
 assert 'E0603'in codes and not(codes-{'E0603','E0599'}),'UNATTRIBUTABLE_COMPILE_FAILURE'
 assert any('private'in v['message']and v['code']['code']=='E0603'for v in messages)
 # Rust privacy checking stops before method resolution for this private view.
 # E0603 is the required boundary, not a fabricated missing-method diagnostic.
 return sorted(codes)

def run(repo,rlib,guard,out):
 rows=[]
 with tempfile.TemporaryDirectory(prefix='dev09-private-api-')as tmp:
  for name,file,method in PROBES:
   argv=['rustup','run','1.85.0','rustc','--edition=2024','--error-format=json',str(repo/ROOT/'fixtures'/file),'--extern','genezis_runtime='+str(rlib),'-L','dependency='+str(rlib.parent),'--out-dir',tmp]
   p=subprocess.run(argv,capture_output=True,timeout=60)
   for stream,raw in [('stdout',p.stdout),('stderr',p.stderr)]:guard.persist(out/'logs'/(name+'.'+stream+'.txt'),raw)
   assert p.returncode==1
   if method is not None:assert ('.'+method+'(')in(repo/ROOT/'fixtures'/file).read_text()
   rows.append(dict(id=name,actual_exit=1,codes=check(p.stderr,method),fixture_sha256=sha((repo/ROOT/'fixtures'/file).read_bytes()),boundary='private trusted API; method resolution not reached'if method else'private trusted API',argv=argv))
 return dict(status='PRIVATE_HANDLER_CONTEXT_SCOPED_READ_DIRECT_SEND_REJECTED',probes=rows,product_tests_reexecuted=False)

def validate(repo,out):
 receipt=json.loads((out/'PRIVATE_API_RECEIPT.json').read_bytes());assert receipt['status']=='PRIVATE_HANDLER_CONTEXT_SCOPED_READ_DIRECT_SEND_REJECTED'and receipt['product_tests_reexecuted']is False
 assert [r['id']for r in receipt['probes']]==[p[0]for p in PROBES]
 for row,(name,file,method)in zip(receipt['probes'],PROBES):
  assert row['actual_exit']==1 and row['codes']==check((out/'logs'/(name+'.stderr.txt')).read_bytes(),method)
  assert row['fixture_sha256']==sha((repo/ROOT/'fixtures'/file).read_bytes())
 return receipt
