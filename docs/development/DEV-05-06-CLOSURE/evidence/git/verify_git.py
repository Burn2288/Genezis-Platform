import subprocess,json,pathlib,hashlib,datetime
OUT=pathlib.Path(__file__).resolve().parent
ROOT=OUT.parent.parent
pairs=[('DEV01','628af18056dfcfc08846f548ce890a5feec5dead','8df0d9d62f708e18dd28e694ce4bded86b760d28'),('DEV02','085a0461b2b6269782da87ffd485e4279bd81c5d','6bd65536a27f46b499aed826e44293950c301d7b'),('DEV03','a0443a6546721da9fc9aa16e1f44632ea0210cad','8d4a5d8543b98da2df0a1369a0c5542daafb2097'),('DEV04','25d8bb63224bd7f491de4323865962846bdfaabc','d0fc8777511ee9fc2810b6719ab48d0f27bcf12d'),('DEV05','5a80dd16efa837bbdf9c073a362a269621fbea07','389691da75e27c15cf8dd07607af4fa87228184c'),('DEV06','ec2534650b3b61b9c6fa7c281153ac7987bee980','88bbec838000f2a39eebfb95d84ad554b3348327')]
def git(*args):return subprocess.check_output(['git',*args])
def rev(s):return git('rev-parse',s).decode().strip()
def write(n,v): (OUT/n).write_text(json.dumps(v,ensure_ascii=False,indent=2)+'\n')
def tree(s):
 r={}
 for raw in git('ls-tree','-r','-z',s).split(b'\0'):
  if raw:
   meta,p=raw.split(b'\t',1);mode,kind,blob=meta.decode().split();r[p.decode()]={'mode':mode,'type':kind,'blob':blob}
 return r
def ancestor(a,b):
 p=subprocess.run(['git','merge-base','--is-ancestor',a,b]);assert p.returncode in (0,1);return p.returncode==0
refs={line.split()[1]:line.split()[0] for line in (OUT/'remote_refs.txt').read_text().splitlines()}
main=refs['refs/heads/main'];candidate='191ca1532308d520851ecbaea964143e3e269283';ct=tree(candidate)
results=[]
for label,x,d in pairs:
 xt,dt=tree(x),tree(d)
 changed=[p for p,v in xt.items() if dt.get(p)!=v]
 added=sorted(set(dt)-set(xt))
 write(label+'_X_tree.json',xt);write(label+'_D_tree.json',dt)
 result={'package':label,'source':x,'source_tree':rev(x+'^{tree}'),'delivery':d,'delivery_tree':rev(d+'^{tree}'),'source_ancestor_delivery':ancestor(x,d),'delivery_ancestor_candidate':ancestor(d,candidate),'source_entries':len(xt),'delivery_entries':len(dt),'changed_or_missing_source_entries':changed,'added_paths':added,'frozen_d2_source':rev(x+':docs/d2/v2'),'frozen_d2_delivery':rev(d+':docs/d2/v2')}
 results.append(result)
# Hash actual complete candidate blobs using one batch process, without checkout interpretation.
p=subprocess.Popen(['git','cat-file','--batch'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
for path,row in ct.items():
 p.stdin.write((row['blob']+'\n').encode());p.stdin.flush()
 header=p.stdout.readline().split();size=int(header[2]);data=p.stdout.read(size);assert len(data)==size;assert p.stdout.read(1)==b'\n'
 row['bytes']=size;row['sha256']=hashlib.sha256(data).hexdigest()
p.stdin.close();p.wait();assert p.returncode==0
write('candidate_files.json',ct)
mt=tree(main);write('main_tree.json',mt)
delta=[{'path':path,'status':'added' if path not in mt else 'deleted' if path not in ct else 'modified','before':mt.get(path),'after':ct.get(path)} for path in sorted(set(mt)|set(ct)) if (mt.get(path) or {})!={k:v for k,v in ct.get(path,{}).items() if k in ('mode','type','blob')}]
write('delta_main.json',delta)
# Classification is mechanical; it does not assert semantic completeness or absence of TODOs.
write('candidate_path_categories.json',{name:[x for x in ct if test(x)] for name,test in [('product',lambda x:x.startswith(('apps/','crates/'))),('documentation',lambda x:x.startswith('docs/')),('other',lambda x:not x.startswith(('apps/','crates/','docs/'))),('suspicious_names',lambda x:any(c in x.split('/') for c in ('.env','target','node_modules','.DS_Store')))]})
report={'scope':'Git integrity only; no independent audit PASS or merge authorization','observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'snapshot_candidate':candidate,'candidate_tree':rev(candidate+'^{tree}'),'candidate_is_final_merge_candidate':False,'candidate_note':'Technical closure snapshot fixed by Chief; report delivery commit is a later documentation-only commit stated externally, never embedded recursively','main':main,'main_tree':rev(main+'^{tree}'),'main_ancestor_candidate':ancestor(main,candidate),'frozen_d2_expected':'edc8f929ceea476e7a3a269e6417b69d10247f5f','packages':results,'candidate_entries':len(ct),'delta_main_entries':len(delta),'all_x_to_d_preserved':all(not r['changed_or_missing_source_entries'] for r in results),'all_d2_preserved':all(r['frozen_d2_source']==r['frozen_d2_delivery']=='edc8f929ceea476e7a3a269e6417b69d10247f5f' for r in results),'limitations':['Snapshot excludes later report delivery and subsequent S5 follow-up; no self-SHA','Semantic scope disposition supplied by Chief: historical D2/process/workspace files retained, no foreign implementation','No merge performed; audit1 DEV06, audit2 and exact owner permission remain separate gates']}
baseline=tree(pairs[-1][2])
changed=[path for path,row in baseline.items() if {k:v for k,v in ct.get(path,{}).items() if k in ('mode','type','blob')}!=row]
added=sorted(set(ct)-set(baseline))
allowed=lambda path:path=='.github/workflows/dev06-independent-qualification.yml' or path.startswith('docs/development/DEV-05-06-CLOSURE/')
violations=[path for path in added if not allowed(path)]
assert not changed, changed
assert not violations, violations
report['d6_preservation']={'baseline':pairs[-1][2],'baseline_entries':len(baseline),'changed_or_missing':changed,'added_paths':added,'unexpected_added_paths':violations,'allowed_new_paths':['.github/workflows/dev06-independent-qualification.yml','docs/development/DEV-05-06-CLOSURE/**']}
report['scope_disposition']={'authority':'Chief instruction in current task','historical_root_D2_process_workspace':'retain D6 entries unchanged','new_implementation':'none; additions restricted to closure evidence and workflow','unfinished_items':'S5 redaction follow-up and independent audit/owner merge gates tracked by Chief, not product completion claims'}
report['evidence_sha256']={str(f.relative_to(ROOT)):hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(OUT.iterdir()) if f.is_file()}
(ROOT/'GIT_INTEGRITY.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({k:report[k] for k in ('candidate_entries','delta_main_entries','all_x_to_d_preserved','all_d2_preserved')}))
