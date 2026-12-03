"""Finite failure-only diagnostics. Never qualification authority."""
import sys;sys.dont_write_bytecode=True
import argparse,hashlib,json,os,re,stat,tempfile,shutil
from pathlib import Path,PurePosixPath
from dev09_common import git
from dev09_binding import validate_binding

SAFE_CLASSES={'AssertionError','TimeoutExpired','CalledProcessError','FileNotFoundError','PermissionError','ValueError','KeyError','TypeError','OSError','PrivateOutputBlocked','JSONDecodeError'}
def summary(step='unknown',exit_code=None,error=None,missing=None):
 step=step if step in {'preflight','dev08-regression','locked-build','new-module-tests','dev09-native','postprocess','collector'} else 'unknown'
 cls=type(error).__name__ if error is not None else 'Unknown'
 if cls not in SAFE_CLASSES:cls='Unknown'
 print(json.dumps(dict(diagnostic='DEV09_FAILURE',step=step,actual_exit=exit_code if type(exit_code)is int else None,failure_class=cls,missing_count=missing if type(missing)is int else None)),flush=True)

def guard_for(repo):
 sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
 from privacy import Guard
 g=Guard();g.register('DEV08_PRIVATE_');g.register('DEV09_PRIVATE_');return g

def read_regular(output,relative):
 # Open every directory without following links, including output ancestors.
 path=output.absolute();fd=os.open(path.anchor,os.O_RDONLY|os.O_DIRECTORY)
 try:
  for part in path.parts[1:]+PurePosixPath(relative).parts[:-1]:
   nxt=os.open(part,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,dir_fd=fd);os.close(fd);fd=nxt
  leaf=os.open(PurePosixPath(relative).name,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=fd)
  with os.fdopen(leaf,'rb') as stream:
   assert stat.S_ISREG(os.fstat(stream.fileno()).st_mode)
   return stream.read()
 finally:os.close(fd)

def walk_error(error):raise error

def publish(output,stage,allowed,metadata,guard,failure_stage):
 # Production caller obtains this exact finite list from validate_binding(Source).
 allowed=set(allowed)
 assert all(isinstance(p,str) and not PurePosixPath(p).is_absolute() and '..' not in PurePosixPath(p).parts and str(PurePosixPath(p))==p for p in allowed)
 assert 'DIAGNOSTIC_MANIFEST.json' not in allowed
 assert not stage.exists() and not stage.is_symlink()
 stage.parent.mkdir(parents=True,exist_ok=True)
 manifest=dict(status='PARTIAL',ready=False,production_ready=False,achieved_level='NONE',failure_stage=failure_stage,internal_cause='UNKNOWN',**metadata)
 hashes={};reason=None;filename=None
 scratch=Path(tempfile.mkdtemp(prefix='dev09-diagnostic-',dir=stage.parent))
 try:
  try:
   # Refuse symlink ancestors, including a symlink output root, without traversal.
   for ancestor in [output,*output.parents]:
    if ancestor.is_symlink():reason='SYMLINK';break
   if reason is None and output.exists():
    if not stat.S_ISDIR(output.lstat().st_mode):reason='NONREGULAR'
    else:
     for base,dirs,files in os.walk(output,followlinks=False,onerror=walk_error):
      for name in sorted(dirs+files):
       path=Path(base)/name;rel=path.relative_to(output).as_posix();mode=path.lstat().st_mode
       if stat.S_ISLNK(mode):reason='SYMLINK'
       elif stat.S_ISDIR(mode):
        if not any(p.startswith(rel+'/') for p in allowed):reason='UNLISTED'
        else:continue
       elif not stat.S_ISREG(mode):reason='NONREGULAR'
       elif rel not in allowed:reason='UNLISTED'
       else:
        data=read_regular(output,rel)
        try:guard.inspect(data)
        except Exception:reason='PRIVACY_BLOCKED'
        if reason is None and rel=='RESULT.json':
         value=json.loads(data)
         if value.get('ready') is not False or value.get('production_ready') is not False or value.get('achieved_level')!='NONE' or value.get('status') not in ('PARTIAL','DEV09_ENGINEERING_EXECUTION_COMPLETE_PENDING_DELIVERY'):reason='FALSE_SUCCESS'
        if reason is None:
         dest=scratch/rel;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data);hashes[rel]=hashlib.sha256(data).hexdigest()
       if reason:
        filename=rel if rel in allowed else 'UNLISTED_OUTPUT';break
      if reason:break
  except Exception:
   reason='READ_REJECTED';filename=None
  if reason:
   shutil.rmtree(scratch);scratch.mkdir();hashes={}
  manifest.update(reason=reason or 'FINITE_PARTIAL_PRESERVED',filename=filename,hashes=hashes,missing=sorted(allowed-set(hashes)),missing_count=len(allowed-set(hashes)))
  guard.persist(scratch/'DIAGNOSTIC_MANIFEST.json',(json.dumps(manifest,indent=2)+'\n').encode())
  scratch.rename(stage)
  return manifest
 finally:
  if scratch.exists():shutil.rmtree(scratch)

def main(a):
 repo=a.repo.resolve();guard=guard_for(repo)
 # Context strings are accepted only in fixed lexical domains; no exception text.
 def safe(value,pattern):return value if re.fullmatch(pattern,value or '') else None
 metadata=dict(source=safe(git(repo,'rev-parse','HEAD').decode().strip(),r'[0-9a-f]{40}'),tree=safe(git(repo,'rev-parse','HEAD^{tree}').decode().strip(),r'[0-9a-f]{40}'),control=safe(os.getenv('DEV09_CONTROL_SHA'),r'[0-9a-f]{40}'),run=safe(os.getenv('GITHUB_RUN_ID'),r'[0-9]+'),attempt=safe(os.getenv('GITHUB_RUN_ATTEMPT'),r'[0-9]+'))
 try:
  binding=json.loads(a.binding.read_bytes());validate_binding(repo,binding)
  assert metadata['source']==binding['source'] and metadata['tree']==binding['tree']
 except Exception:
  # No unvalidated allowlist or payload is ever used.
  assert not a.stage.exists();a.stage.mkdir(parents=True)
  guard.persist(a.stage/'DIAGNOSTIC_MANIFEST.json',(json.dumps(dict(status='PARTIAL',ready=False,production_ready=False,achieved_level='NONE',internal_cause='UNKNOWN',reason='BINDING_REJECTED',hashes={},missing=[],missing_count=None,**metadata))+'\n').encode());return
 publish(a.output,a.stage,binding['artifact_paths'],metadata,guard,a.failure_stage)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','binding','output','stage'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--failure-stage',choices=['runner','collector'],required=True);a=p.parse_args()
 try:main(a)
 except Exception as error:summary(error=error);raise SystemExit(1)
