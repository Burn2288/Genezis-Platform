"""Portable DEV10 report DTOs and fail-closed synthetic reporting preflight primitives.
No product runner, old semantic adapter, authority constructor or qualification PASS.
"""
import sys;sys.dont_write_bytecode=True
import hashlib,json,os,re,stat,tempfile,shutil
from pathlib import Path,PurePosixPath
from dataclasses import dataclass
from collections import Counter
VERSION='DEV10_REPORT_PROTO_V1'
GROUPS=tuple('DEV10-'+g for g in 'ABCDEFGHIJKLMNOPQRS')
@dataclass(frozen=True)
class RawResult:
 source:str
 tree:str
 ordinary_counter:dict
 isolated_counter:dict
 status:str
@dataclass(frozen=True)
class CollectorManifest:
 source:str
 tree:str
 status:str
 verified_groups:tuple

def reject(code):raise ValueError(code)
def require(value,code):
 if not value:reject(code)
def digest(data):return hashlib.sha256(data).hexdigest()
def encoded(value):return (json.dumps(value,sort_keys=True,indent=2)+'\n').encode()
def safe_path(value):
 # Validate Git/artifact keys BEFORE any native join. A POSIX-looking key can
 # still be a Windows drive, NTFS stream, device or normalized filename alias.
 require(type(value)is str and bool(value)and value!='.'and not any(ord(c)<32 or ord(c)==127 or c in ':\\<>"|?*'for c in value),'PATH')
 p=PurePosixPath(value);require(not p.is_absolute()and '..'not in p.parts and str(p)==value,'PATH')
 for part in p.parts:
  require(not part.endswith((' ','.')),'PATH')
  stem=part.split('.')[0].rstrip(' ').upper()
  require(stem not in {'CON','PRN','AUX','NUL','CONIN$','CONOUT$'}and re.fullmatch(r'(?:COM|LPT)[1-9¹²³]',stem)is None,'PATH')
 return p

def safe_paths(values):
 # Case aliases also affect parent directories (A/x and a/y), not only leaves.
 aliases={};seen=set()
 for value in values:
  parts=safe_path(value).parts;require(value not in seen,'PATH_ALIAS');seen.add(value)
  for n in range(1,len(parts)+1):
   prefix='/'.join(parts[:n]);key=prefix.casefold()
   require(key not in aliases or aliases[key]==prefix,'PATH_ALIAS');aliases[key]=prefix
 return seen

def no_duplicates(pairs):
 value={}
 for k,v in pairs:
  require(k not in value,'DUPLICATE_KEY');value[k]=v
 return value

def depth_scan(data,limit=128):
 depth=0;maximum=0;string=False;escape=False
 for ch in data:
  if string:
   if escape:escape=False
   elif ch==92:escape=True
   elif ch==34:string=False
  elif ch==34:string=True
  elif ch in (91,123):
   depth+=1;maximum=max(maximum,depth);require(depth<=limit,'NESTING_LIMIT')
  elif ch in (93,125):depth-=1;require(depth>=0,'JSON_DEPTH')
 require(depth==0 and not string,'JSON_DEPTH');return maximum

def loads(data,max_bytes=1024*1024,max_depth=128):
 require(type(data)is bytes and len(data)<=max_bytes,'SIZE_LIMIT');depth_scan(data,max_depth)
 def nonfinite(value):reject('NONFINITE_NUMBER')
 return json.loads(data.decode('utf-8'),object_pairs_hook=no_duplicates,parse_constant=nonfinite)

def keys(value,expected):require(type(value)is dict and set(value)==set(expected),'FIELDS')
def hex40(value):require(type(value)is str and re.fullmatch('[0-9a-f]{40}',value)is not None,'SOURCE_ID')
def counter(value):
 require(type(value)is dict,'COUNTER')
 for k,v in value.items():require(type(k)is str and bool(k)and type(v)is int and v>0,'COUNTER')
 return value

def raw_result(value):
 keys(value,('kind','schema','source','tree','ordinary_counter','isolated_counter','status'))
 require(value['kind']=='RAW_RESULT'and value['schema']==VERSION,'RAW_KIND')
 hex40(value['source']);hex40(value['tree']);counter(value['ordinary_counter']);counter(value['isolated_counter'])
 require(value['status']in ('PARTIAL','EXECUTION_COMPLETE'),'RAW_STATUS')
 return RawResult(value['source'],value['tree'],value['ordinary_counter'],value['isolated_counter'],value['status'])

def collector_manifest(value):
 keys(value,('kind','schema','source','tree','status','verified_groups'))
 require(value['kind']=='COLLECTOR_MANIFEST'and value['schema']==VERSION,'MANIFEST_KIND')
 hex40(value['source']);hex40(value['tree']);require(value['status']=='SYNTHETIC_METADATA_VERIFIED','MANIFEST_STATUS')
 require(value['verified_groups']==[],'METADATA_CANNOT_VERIFY_PRODUCT')
 return CollectorManifest(value['source'],value['tree'],value['status'],tuple(value['verified_groups']))

class PrivacyBlocked(ValueError):pass
class Guard:
 def __init__(self):self.patterns=[b'DEV07_PRIVATE_',b'DEV08_PRIVATE_',b'DEV09_PRIVATE_',b'DEV10_PRIVATE_']
 def register(self,value):
  import base64,urllib.parse
  if type(value)is str:value=value.encode()
  require(type(value)is bytes and bool(value),'PRIVATE_PATTERN')
  self.patterns.extend([value,base64.b64encode(value),base64.urlsafe_b64encode(value),urllib.parse.quote_from_bytes(value,safe='').encode(),json.dumps(value.decode(errors='replace'))[1:-1].encode()])
 def inspect(self,data):
  if any(p in data for p in self.patterns)or re.search(rb'postgres(?:ql)?://|-----BEGIN (?:RSA |EC |OPENSSH |ENCRYPTED )?PRIVATE KEY-----',data):raise PrivacyBlocked('PRIVATE_OUTPUT_BLOCKED')
 def persist(self,path,data):self.inspect(data);path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data)

def regular_bytes(root,relative):
 # All parent opens are nofollow on Linux; portable metadata collect rejects links
 # before read. Fresh controlled staging has no concurrently writable inputs.
 safe_path(relative);root=Path(root)
 for p in [root,*root.parents]:require(not p.is_symlink(),'SYMLINK')
 path=root.joinpath(*PurePosixPath(relative).parts)
 for p in [path,*list(path.parents)[:len(PurePosixPath(relative).parts)-1]]:require(not p.is_symlink(),'SYMLINK')
 mode=path.lstat().st_mode;require(stat.S_ISREG(mode),'NONREGULAR')
 if hasattr(os,'O_NOFOLLOW'):
  fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
  with os.fdopen(fd,'rb')as f:
   require(stat.S_ISREG(os.fstat(f.fileno()).st_mode),'NONREGULAR');return f.read()
 return path.read_bytes()

def finite_files(root,allowed):
 allowed=safe_paths(allowed);root=Path(root)
 require(root.is_dir()and not root.is_symlink(),'OUTPUT_ROOT')
 for p in [root,*root.parents]:require(not p.is_symlink(),'SYMLINK')
 actual=set()
 for p in root.rglob('*'):
  require(not p.is_symlink(),'SYMLINK');rel=p.relative_to(root).as_posix();safe_path(rel)
  if p.is_dir():require(any(v.startswith(rel+'/')for v in allowed),'UNLISTED_DIRECTORY')
  else:require(stat.S_ISREG(p.lstat().st_mode)and rel in allowed,'OUTPUT_OBJECT');actual.add(rel)
 return actual

def validate_control(control):
 keys(control,('schema','status','source','tree','workflow_sha256','program_sha256','artifact_paths','expected_ordinary','expected_isolated','product_execution'))
 require(control['schema']==VERSION and control['status']=='SYNTHETIC_ONLY_NOT_FROZEN','CONTROL_STATUS')
 hex40(control['source']);hex40(control['tree'])
 require(type(control['artifact_paths'])is list and len(set(control['artifact_paths']))==len(control['artifact_paths']),'ALLOWLIST')
 for p in control['artifact_paths']:safe_path(p)
 require(set(control['artifact_paths'])=={'RAW_RESULT.json','nested/MANIFEST.json','PACKAGE.json'},'PROTO_FINITE_PROFILE')
 require(type(control['program_sha256'])is dict and control['program_sha256'],'PINS')
 for p,h in control['program_sha256'].items():safe_path(p);require(type(h)is str and re.fullmatch('[0-9a-f]{64}',h),'PINS')
 require(type(control['workflow_sha256'])is str and re.fullmatch('[0-9a-f]{64}',control['workflow_sha256']),'WORKFLOW_PIN')
 counter(control['expected_ordinary']);counter(control['expected_isolated'])
 require(control['product_execution']=='NOT_RUN','METADATA_CANNOT_BE_PRODUCT')

def verify_package(root,control,guard):
 validate_control(control);require(finite_files(root,control['artifact_paths'])==set(control['artifact_paths']),'FINITE_SET')
 value=loads(regular_bytes(root,'PACKAGE.json'));keys(value,('schema','source','tree','hashes','rows','raw_path','nested_manifest_path','ready','production_ready','achieved_level'))
 require(value['schema']==VERSION and value['source']==control['source']and value['tree']==control['tree'],'SUBJECT')
 require(value['ready']is False and value['production_ready']is False and value['achieved_level']=='NONE','FALSE_READY')
 require(set(value['hashes'])==set(control['artifact_paths'])-{'PACKAGE.json'},'HASH_SET')
 for p in control['artifact_paths']:
  data=regular_bytes(root,p);guard.inspect(data)
  if p!='PACKAGE.json':require(digest(data)==value['hashes'][p],'HASH_MISMATCH')
 require(value['raw_path']=='RAW_RESULT.json'and value['nested_manifest_path']=='nested/MANIFEST.json','RESULT_PATHS')
 raw=raw_result(loads(regular_bytes(root,value['raw_path'])));nested=collector_manifest(loads(regular_bytes(root,value['nested_manifest_path'])))
 require(raw.source==nested.source==control['source']and raw.tree==nested.tree==control['tree'],'NESTED_SUBJECT')
 require(raw.ordinary_counter==control['expected_ordinary']and raw.isolated_counter==control['expected_isolated'],'COUNTER_MISMATCH')
 rows=value['rows'];require(type(rows)is list and [r.get('id')for r in rows]==list(GROUPS),'CRITERIA')
 for row in rows:
  keys(row,('id','status','actual_exit','execution_source'))
  require(row['status']=='NOT_RUN'and row['actual_exit']is None and row['execution_source']is None,'METADATA_CANNOT_BE_PRODUCT')
 # Caller gets compact verification DTO. Counters are accessed only through
 # separately validated RawResult, never by indexing compact manifest.
 return CollectorManifest(control['source'],control['tree'],'SYNTHETIC_METADATA_VERIFIED',())

def summary(step,code,error,missing):
 allowed={'prepare','child','postprocess','collect','privacy','cleanup'}
 return dict(status='SYNTHETIC_PARTIAL',step=step if step in allowed else'unknown',actual_exit=code if type(code)is int else None,error_class=type(error).__name__ if type(error).__name__ in {'ValueError','PrivacyBlocked','TimeoutError','OSError'}else'Unknown',missing_count=missing if type(missing)is int else None,product_execution='NOT_RUN')

def publish_partial(root,destination,control,guard,failure):
 validate_control(control);require(not destination.exists()and not destination.is_symlink(),'STAGE_EXISTS')
 for p in [destination,*destination.parents]:require(not p.is_symlink(),'SYMLINK_STAGE')
 destination.parent.mkdir(parents=True,exist_ok=True)
 scratch=Path(tempfile.mkdtemp(prefix='dev10-partial-',dir=destination.parent));hashes={};reason='FINITE_PARTIAL'
 try:
  try:
   actual=finite_files(root,control['artifact_paths']) if root.exists()else set()
   for p in sorted(actual):
    data=regular_bytes(root,p);guard.persist(scratch/p,data);hashes[p]=digest(data)
   # Successful-looking product/readiness claims are never exported as partial.
   if 'PACKAGE.json'in actual:
    v=loads(regular_bytes(root,'PACKAGE.json'));require(v['ready']is False and v['production_ready']is False,'FALSE_READY')
  except (ValueError,OSError,KeyError,TypeError):
   shutil.rmtree(scratch);scratch.mkdir();hashes={};reason='PAYLOAD_REJECTED_SAFE_METADATA_ONLY'
  m=dict(schema=VERSION,status='PARTIAL',source=control['source'],tree=control['tree'],reason=reason,hashes=hashes,missing=sorted(set(control['artifact_paths'])-set(hashes)),failure=failure,product_execution='NOT_RUN',ready=False,production_ready=False,achieved_level='NONE')
  guard.persist(scratch/'DIAGNOSTIC_MANIFEST.json',encoded(m));scratch.rename(destination);return m
 finally:
  if scratch.exists():shutil.rmtree(scratch)

def git_bytes(repo,*args):
 import subprocess
 return subprocess.check_output(['git','-C',str(repo),*args])
def verify_source(repo,control,workflow_bytes):
 validate_control(control);require(git_bytes(repo,'rev-parse','HEAD').decode().strip()==control['source'],'SOURCE_HEAD')
 require(git_bytes(repo,'rev-parse','HEAD^{tree}').decode().strip()==control['tree'],'SOURCE_TREE')
 for p,h in control['program_sha256'].items():
  safe_path(p);require(digest(git_bytes(repo,'show',control['source']+':'+p))==h,'SOURCE_PIN')
  require(digest(regular_bytes(repo,p))==h,'WORKTREE_PIN')
 require(digest(workflow_bytes)==control['workflow_sha256'],'WORKFLOW_PIN')
 return dict(status='SOURCE_METADATA_VERIFIED',source=control['source'],tree=control['tree'],product_execution='NOT_RUN')

def run_metadata_cli(mode,control_path,output_path,timeout=10):
 """Actual runner boundary, restricted to our proto CLI; never product argv."""
 import subprocess,time
 require(mode in {'synthetic-build','synthetic-collect'},'NON_METADATA_CHILD')
 require(type(timeout)in (int,float)and timeout>0,'TIMEOUT')
 argv=[sys.executable,str(Path(__file__).with_name('dev10_preflight.py')),mode,'--control',str(control_path),'--output',str(output_path)]
 start=time.monotonic()
 try:
  p=subprocess.run(argv,capture_output=True,timeout=timeout,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'));code=p.returncode;stdout=p.stdout;stderr=p.stderr
 except subprocess.TimeoutExpired as error:code=124;stdout=error.stdout or b'';stderr=error.stderr or b''
 guard=Guard();guard.inspect(stdout);guard.inspect(stderr)
 return dict(argv=argv,actual_exit=code,duration_seconds=time.monotonic()-start,stdout=stdout,stderr=stderr,product_execution='NOT_RUN')

def retain_first_failure(current,candidate):
 """Cleanup/collector errors never replace the primary failure record."""
 return current if current is not None else candidate
