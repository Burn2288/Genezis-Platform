"""Read-only Source→Delivery preservation; separate Handoff is not Source."""
import sys;sys.dont_write_bytecode=True
from dev09_common import git,sha,safe_path,ROOT

def entries(repo,commit):
 raw=git(repo,'ls-tree','-r','-z',commit);out={}
 for row in raw.split(b'\0'):
  if not row:continue
  meta,path=row.split(b'\t',1);mode,kind,blob=meta.decode().split();name=path.decode();safe_path(name)
  out[name]=(mode,kind,blob)
 return out

def verify_delivery(repo,binding,delivery):
 source=binding['source'];assert source!=delivery
 a=entries(repo,source);b=entries(repo,delivery)
 for p,value in a.items():assert b.get(p)==value,'SOURCE_ENTRY_CHANGED:'+p
 allowed={str(ROOT/'evidence/final'/safe_path(p))for p in binding['artifact_paths']}
 assert set(b)-set(a)==allowed,'DELIVERY_OUTPUT_SET_MISMATCH'
 for p in allowed:assert b[p][0]=='100644'and b[p][1]=='blob','NONREGULAR_DELIVERY_ENTRY'
 # Hashes bind raw output bytes independently from producer summary/status.
 hashes={p:sha(git(repo,'show',delivery+':'+p))for p in sorted(allowed)}
 return dict(source=source,source_tree=git(repo,'rev-parse',source+'^{tree}').decode().strip(),delivery=delivery,delivery_tree=git(repo,'rev-parse',delivery+'^{tree}').decode().strip(),preserved_source_entries=len(a),output_sha256=hashes,production_ready=False,achieved_level='NONE')
