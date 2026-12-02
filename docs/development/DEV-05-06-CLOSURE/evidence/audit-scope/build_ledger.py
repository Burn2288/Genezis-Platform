"""Read-only Git evidence for audit preparation; does not execute an auditor/CI."""
import hashlib,json,subprocess
from pathlib import Path
BASE='88bbec838000f2a39eebfb95d84ad554b3348327'
X6='ec2534650b3b61b9c6fa7c281153ac7987bee980'
ROOT=Path(__file__).resolve().parents[5]
OUT=Path(__file__).resolve().parent
P=[
('DEV-01','628af18056dfcfc08846f548ce890a5feec5dead','8df0d9d62f708e18dd28e694ce4bded86b760d28','docs/auditor/DEV-01-REAUDIT-2026-11-29-R1/AUDIT_REPORT.md',['apps/core','crates/contracts','crates/runtime/src/config','Cargo.toml','Cargo.lock','rust-toolchain.toml']),
('DEV-02','085a0461b2b6269782da87ffd485e4279bd81c5d','6bd65536a27f46b499aed826e44293950c301d7b','docs/auditor/DEV-02-REAUDIT-2026-11-30-R1/AUDIT_REPORT.md',['crates/runtime/src/release_authorization','crates/runtime/tests/dev02_release_authorization.rs']),
('DEV-03','a0443a6546721da9fc9aa16e1f44632ea0210cad','8d4a5d8543b98da2df0a1369a0c5542daafb2097','docs/auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md',['crates/contracts/src/release_manifest','crates/contracts/tests/release_manifest.rs','crates/runtime/src/release_integrity','crates/runtime/src/release_verification','crates/runtime/tests/dev03_release_integrity.rs']),
('DEV-04','25d8bb63224bd7f491de4323865962846bdfaabc','d0fc8777511ee9fc2810b6719ab48d0f27bcf12d','docs/auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md',['crates/runtime/src/release_filesystem','crates/runtime/src/release_filesystem_verification','crates/runtime/tests/dev04_release_filesystem.rs']),
('DEV-05','5a80dd16efa837bbdf9c073a362a269621fbea07','389691da75e27c15cf8dd07607af4fa87228184c','docs/auditor/DEV-05-REAUDIT-2026-11-30/FINAL_AUDITOR_VERDICT.md',['apps/core','crates/contracts/src/installed_release_context.rs','crates/contracts/tests/installed_release_context.rs','crates/runtime/src/installed_release_verifier','crates/runtime/src/release_authorization','crates/runtime/src/release_verification','crates/runtime/src/release_filesystem','crates/runtime/src/release_filesystem_verification']),
('DEV-06',X6,BASE,None,['crates/runtime/src/config','crates/runtime/src/effective_config.rs','crates/runtime/src/effective_config','crates/runtime/src/secret_resolver','crates/runtime/src/config_snapshot','crates/runtime/tests/dev06_config_runtime.rs','crates/contracts/src/positive_integer.rs','crates/contracts/tests/positive_integer_order.rs','crates/runtime/src/lib.rs','crates/runtime/Cargo.toml','crates/runtime/tests','Cargo.toml','Cargo.lock']),
]
def git(*args):return subprocess.check_output(['git',*args],cwd=ROOT)
def tree(sha):return git('rev-parse',sha+'^{tree}').decode().strip()
def entries(sha,*paths):
 out={}
 for row in git('ls-tree','-rz','--full-tree',sha,*paths).split(b'\0'):
  if not row:continue
  meta,path=row.split(b'\t',1);mode,kind,blob=meta.decode().split();out[path.decode()]={'mode':mode,'type':kind,'blob':blob}
 return out
def preserve(x,d):
 before=entries(x);after=entries(d);changed=[p for p,v in before.items() if after.get(p)!=v]
 assert not changed,(x,d,changed)
 return {'source_entries':len(before),'preserved':len(before),'added':len(set(after)-set(before)),'changed_or_missing':[]}
base=entries(BASE)
ledger={'kind':'ENGINEERING_AUDIT_PREPARATION_NOT_A_VERDICT','base_delivery':BASE,'base_tree':tree(BASE),'qualified_source':X6,'source_tree':tree(X6),'frozen_D2_subtree':git('rev-parse',BASE+':docs/d2/v2').decode().strip(),'merge_candidate':'UNASSIGNED_FINAL_CANDIDATE_REQUIRED','audit_2':'UNASSIGNED_OWNER_APPOINTMENT_REQUIRED','packages':[]}
for name,x,d,report,paths in P:
 row={'package':name,'source':x,'source_tree':tree(x),'delivery':d,'delivery_tree':tree(d),'source_to_delivery':preserve(x,d),'audit_1':'PASS' if report else 'PENDING_NO_VERDICT_IN_BASE','audit_1_report':report,'scope_prefixes':paths,'candidate_paths_at_D6':sorted(entries(BASE,*paths)),'changed_scope_paths_since_accepted_source':git('diff','--name-only',x,BASE,'--',*paths).decode().splitlines()}
 row['scope_byte_identical_to_old_source']=not row['changed_scope_paths_since_accepted_source']
 if report:
  raw=git('show',BASE+':'+report);row['report_blob']=base[report]['blob'];row['report_sha256']=hashlib.sha256(raw).hexdigest();assert b'PASS_FOR_DEV_' in raw
 ledger['packages'].append(row)
norms=['docs/d2/v2/BUILD_RUN_CONFIG.md','docs/d2/v2/RELEASE_TRUST.md','docs/d2/v2/03_ARCHITECTURE.md','docs/d2/v2/08_CONTRACTS.md','docs/d2/v2/09_DATA.md','docs/d2/v2/OPERATIONAL_STORAGE.md','docs/d2/v2/15_ACCEPTANCE.md','docs/d2/v2/IMPLEMENTATION_LEVEL_MATRIX.csv','docs/d2/v2/schemas/deployment-config.schema.json','docs/d2/v2/schemas/release-manifest.schema.json','docs/d2/v2/schemas/release-authorization.schema.json','docs/d2/v2/schemas/trusted-issuer-registry.schema.json']
product=entries(BASE,'apps/core','crates/contracts','crates/runtime','Cargo.toml','Cargo.lock','rust-toolchain.toml')
covered=set().union(*(set(row['candidate_paths_at_D6']) for row in ledger['packages']))
ledger['candidate_product_entries']=len(product)
ledger['candidate_product_uncovered_paths']=sorted(set(product)-covered)
assert not ledger['candidate_product_uncovered_paths'],ledger['candidate_product_uncovered_paths']
ledger['normative_inputs']=[{'path':p,**base[p],'sha256':hashlib.sha256(git('show',BASE+':'+p)).hexdigest()} for p in norms]
task_sha='6c257199d94579d6225edcff8bf3d3b3915833ec'
task_path='docs/development/DEV-05-06-CLOSURE/ENGINEER_PROMPT.txt'
ledger['closure_task']={'commit':task_sha,'tree':tree(task_sha),'path':task_path,'blob':entries(task_sha,task_path)[task_path]['blob'],'sha256':hashlib.sha256(git('show',task_sha+':'+task_path)).hexdigest()}
ledger['candidate_to_final_applicability']='Historical PASS applies to its exact objects. Review all listed source deltas and full current scope, bind new evidence to final immutable candidate M, and reassess after any input change.'
assert ledger['base_tree']=='2933bf22ee78f572cae42579d263d5e9de3740a7'
assert ledger['source_tree']=='c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
assert ledger['frozen_D2_subtree']=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
(OUT/'SCOPE_LEDGER.json').write_text(json.dumps(ledger,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'packages':len(P),'D6_source_preservation':ledger['packages'][-1]['source_to_delivery'],'audit2':ledger['audit_2']},ensure_ascii=False))
