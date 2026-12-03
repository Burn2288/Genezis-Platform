"""Attributable compiler negatives against the actual compiled runtime rlib."""
import sys;sys.dont_write_bytecode=True
import json,subprocess,tempfile
from pathlib import Path
from dev09_common import ROOT,sha
PROBES=[('private-handler','private_handler.rs',None),('private-context','private_context.rs',None),('scoped-read','scoped_read_bypass.rs','query_unscoped'),('direct-send','direct_send_bypass.rs','direct_send')]

def check(stderr,method,source=None):
 messages=[]
 for line in stderr.splitlines():
  try:value=json.loads(line)
  except ValueError:continue
  if value.get('level')=='error'and value.get('code'):messages.append(value)
 codes={v['code']['code']for v in messages}
 assert 'E0603'in codes and not(codes-{'E0603','E0599'}),'UNATTRIBUTABLE_COMPILE_FAILURE'
 assert any('private'in v['message']and v['code']['code']=='E0603'for v in messages)
 if source is not None:
  assert all(any(span.get('is_primary')and span['file_name']==source and span['line_start']==1 for span in v['spans'])for v in messages if v['code']['code']=='E0603')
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
   rows.append(dict(id=name,actual_exit=1,codes=check(p.stderr,method,argv[6]),fixture_sha256=sha((repo/ROOT/'fixtures'/file).read_bytes()),boundary='private trusted API; method resolution not reached'if method else'private trusted API',argv=argv))
 return dict(status='PRIVATE_HANDLER_CONTEXT_SCOPED_READ_DIRECT_SEND_REJECTED',probes=rows,product_tests_reexecuted=False)

def validate(repo,out):
 receipt=json.loads((out/'PRIVATE_API_RECEIPT.json').read_bytes());assert receipt['status']=='PRIVATE_HANDLER_CONTEXT_SCOPED_READ_DIRECT_SEND_REJECTED'and receipt['product_tests_reexecuted']is False
 assert [r['id']for r in receipt['probes']]==[p[0]for p in PROBES]
 for row,(name,file,method)in zip(receipt['probes'],PROBES):
  assert row['actual_exit']==1 and row['codes']==check((out/'logs'/(name+'.stderr.txt')).read_bytes(),method,row['argv'][6])
  assert row['fixture_sha256']==sha((repo/ROOT/'fixtures'/file).read_bytes())
  from pathlib import PurePosixPath
  argv=row['argv'];assert len(argv)==13 and argv[:6]==['rustup','run','1.85.0','rustc','--edition=2024','--error-format=json']and argv[7]=='--extern'and argv[9]=='-L'and argv[11]=='--out-dir'
  source=PurePosixPath(argv[6]);assert source.is_absolute()and '..'not in source.parts and str(source)==argv[6]
  suffix=(ROOT/'fixtures'/file).as_posix();assert argv[6].endswith('/'+suffix)
  assert argv[8].startswith('genezis_runtime=/')and argv[10].startswith('dependency=/')
  if (out/'logs/locked-build.stdout.txt').exists():
   artifacts=[json.loads(line)for line in(out/'logs/locked-build.stdout.txt').read_bytes().splitlines()if line.startswith(b'{')]
   libraries=[v for v in artifacts if v.get('reason')=='compiler-artifact'and v['target']['name']=='genezis_runtime'and 'lib'in v['target']['kind']];assert len(libraries)==1
   assert argv[8].split('=',1)[1]in libraries[0]['filenames']
 return receipt
