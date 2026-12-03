"""Proto CLI: synthetic report IO only. No product or CI authority."""
import sys;sys.dont_write_bytecode=True
import argparse,json
from pathlib import Path
from reporting import *
def build(root,control):
 validate_control(control);require(not root.exists(),'EXISTS');root.mkdir(parents=True);g=Guard()
 raw=dict(kind='RAW_RESULT',schema=VERSION,source=control['source'],tree=control['tree'],ordinary_counter=control['expected_ordinary'],isolated_counter=control['expected_isolated'],status='EXECUTION_COMPLETE')
 nested=dict(kind='COLLECTOR_MANIFEST',schema=VERSION,source=control['source'],tree=control['tree'],status='SYNTHETIC_METADATA_VERIFIED',verified_groups=[])
 for p,v in [('RAW_RESULT.json',raw),('nested/MANIFEST.json',nested)]:g.persist(root/p,encoded(v))
 package=dict(schema=VERSION,source=control['source'],tree=control['tree'],hashes={p:digest(regular_bytes(root,p))for p in control['artifact_paths']if p!='PACKAGE.json'},rows=[dict(id=g,status='NOT_RUN',actual_exit=None,execution_source=None)for g in GROUPS],raw_path='RAW_RESULT.json',nested_manifest_path='nested/MANIFEST.json',ready=False,production_ready=False,achieved_level='NONE')
 g.persist(root/'PACKAGE.json',encoded(package))
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['synthetic-build','synthetic-collect']);p.add_argument('--control',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
 try:
  c=loads(a.control.read_bytes())
  if a.mode=='synthetic-build':build(a.output,c)
  v=verify_package(a.output,c,Guard());print(json.dumps(dict(status=v.status,source=v.source,tree=v.tree,product_execution='NOT_RUN',criteria='A-S all NOT_RUN',ready=False,production_ready=False,achieved_level='NONE')))
 except Exception as e:print(json.dumps(summary('collect',1,e,None)));return 1
 return 0
if __name__=='__main__':raise SystemExit(main())
