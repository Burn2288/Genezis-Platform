"""Portable actual new-validator negatives; no FIFO, native bodies, WSL or DB."""
import sys;sys.dont_write_bytecode=True
import json,tempfile
from pathlib import Path,PureWindowsPath
from reporting import safe_path,safe_paths,regular_bytes,finite_files,require
from dev10_collect import metadata

BAD=('D:outside','D:/outside','file.json:stream','nested/file.json:stream','nested/D:outside',
     'C:\\outside','\\\\server\\share\\file','//server/share/file','/outside','\\outside',
     '\\\\?\\C:\\outside','\\\\.\\NUL','a/../b','../b','a//b','./a','a/./b','a/', '.', '',
     'file.','file ','nested. /file','CON','nul.txt','aux.json','prn','COM1','lpt9.log',
     'COM¹.txt','LPT²','conin$','conout$.txt','con .txt','a\x00b','a\nb','a\x7fb','a?b','a*b','a|b','a<b','a>b','a"b')

def check():
 checks=[]
 def reject(label,fn,expected='PATH'):
  try:fn()
  except ValueError as e:require(str(e)==expected,'WRONG_REJECTION:'+label);checks.append(label)
  else:raise ValueError('ACCEPTED:'+label)
 with tempfile.TemporaryDirectory(prefix='dev10-portable-paths-')as tmp:
  root=Path(tmp)
  for i,key in enumerate(BAD):
   reject('key-'+str(i),lambda key=key:safe_path(key))
   # These real APIs must reject at the boundary, before native joining/reads.
   reject('regular-read-'+str(i),lambda key=key:regular_bytes(root,key))
   reject('finite-allowlist-'+str(i),lambda key=key:finite_files(root,[key]))
   reject('full-metadata-'+str(i),lambda key=key:metadata(root,{'artifact_paths':[key]},synthetic=True))
  for i,paths in enumerate((['a','A'],['Dir/a','dir/b'],['a','a'])):
   reject('case-or-duplicate-alias-'+str(i),lambda paths=paths:safe_paths(paths),'PATH_ALIAS')
   reject('full-case-alias-'+str(i),lambda paths=paths:metadata(root,{'artifact_paths':paths},True),'PATH_ALIAS')
  for key in ('RAW_RESULT.json','nested/MANIFEST.json','a-b_c/normal 1.json'):
   p=safe_path(key);joined=PureWindowsPath('C:/workspace/package').joinpath(*p.parts)
   require(joined.drive=='C:'and joined.is_relative_to(PureWindowsPath('C:/workspace/package')),'WINDOWS_JOIN_ESCAPE')
   file=root.joinpath(*p.parts);file.parent.mkdir(parents=True,exist_ok=True);file.write_bytes(b'public')
   require(regular_bytes(root,key)==b'public','VALID_KEY');checks.append('valid-'+key)
 return dict(status='DEV10_PORTABLE_NEW_PATH_NEGATIVES_VERIFIED',checks=checks,rejected_keys=list(BAD),native_windows_execution=False,windows_semantics='PureWindowsPath containment model; actual OS qualification not claimed',product_execution='NOT_RUN',body_processes_executed=0,ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':print(json.dumps(check(),indent=2))
