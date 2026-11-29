import subprocess,json,hashlib,pathlib,shutil,re
R=pathlib.Path('docs/d2/v2/evidence/streams/stream-3/resume-01');B='7000614147ee37b1b3ea297880a5f8a4b232acf3';W='e0777cfa792a884062cfe9397a687d69dad029dd'
def blob(s,p):
 x=subprocess.run(['git','show',s+':'+p],capture_output=True);return x.stdout if x.returncode==0 else None
def sha(b):return hashlib.sha256(b).hexdigest() if b is not None else None
inv=json.loads(blob(W,'docs/d2/v2/evidence/streams/stream-3/OWNER_PAUSE_FILES.json'))
rows=[]
for v in inv['dirty_files_before_pause_save']:
 p=v['path'];name=pathlib.Path(p).name
 reason='Preserve accepted source change; reconcile current DDL/keys and complete source-to-reader joins, then validate on exact integrated inputs.';d='fix'
 if name=='FULL_STATE_RECORD_VALIDATION.json':d='reject';reason='Stale 294 transition /101 entity report predates later drafts; retain WIP blob as historical source, do not promote as current evidence.'
 elif name=='check_full_state_records.py':reason='Retain useful record specializers; complete missing download.issue fixture and rerun only with current fixtures and schemas.'
 elif name in ['bootstrap-telegram-identity-source.schema.json','IP-provider-binding.write.v1.schema.json','CR-02.bootstrap.session.establish.v1.schema.json']:reason='Candidate literal bootstrap producer is not security authority; exact S4 CE25(a) receipt/source/writer/transaction preview required before final integration.'
 elif name in ['session-restore-result.schema.json','IP-session.write.v1.schema.json']:reason='Session/refresh source retained; restore barrier must exactly match S4 cold source and canonical genesis before final integration.'
 elif name in ['CR-04.form.preview.v1.schema.json','event_record.entity.schema.json']:d='integrate';reason='Preserve explicit locale readback / explicit event vocabulary additions; retain historical payloads and validate current branch joins.'
 rows.append({'path':p,'source_sha':W,'base_sha256':sha(blob(B,p)),'wip_sha256':sha(blob(W,p)),'disposition':d,'reason':reason,'integration_status':'REVIEWED_PLAN_NOT_YET_APPLIED'})
(R/'WIP_FILE_DISPOSITIONS.json').write_text(json.dumps({'registry':'Per-file evidence for chief DOC-P03; not a second backlog','base_sha':B,'wip_source_sha':W,'files':rows},indent=2)+'\n')
# Every ancestor path is enumerated, including non-owned paths; never restore a complete old tree.
anc=[]
for s in ['f25f74b2663d87748095a87da3f3425c4c4d50c6','593fc6adaa9581222a973f7e76024677a6a9715c','72ec7965956ac482e6b8ce332289bfa52e6435de']:
 for p in subprocess.check_output(['git','diff-tree','--no-commit-id','--name-only','-r',s],text=True).splitlines():
  name=pathlib.Path(p).name
  owned=(p.startswith('docs/d2/v2/schemas/') and not any(x in name for x in ['cold-','recovery-','custody','op-auth','op-case','op-session'])) or name in ['08_CONTRACTS.md','09_DATA.md','10_DELIVERY_STATES.md','AUTOMATA_INVENTORY.csv','COMMAND_CATALOG.json','INTERNAL_PROTOCOLS.json','DATA_DICTIONARY.csv','EVENT_CATALOG.json','IP_TRANSITION_BINDINGS.csv','STATE_SCHEMA_BINDINGS.csv','STATE_TRANSITIONS.csv','TRANSITION_RESULT_TARGETS.csv']
  d='fix' if owned else 'reject';reason='Review endpoint WIP delta, retain chief corrections, validate affected exact source joins; never cherry-pick whole ancestor.' if owned else 'Do not apply ancestor blob: other editor/process/historical evidence; exact S4/S1 source via chief required where semantic dependency exists.'
  if name=='trusted-reviewer-registry.schema.json':d='reject';reason='Already present at chief base; preserve current base byte-for-byte unless explicit source contradiction.'
  anc.append({'ancestor_sha':s,'path':p,'disposition':d,'reason':reason,'ancestor_sha256':sha(blob(s,p))})
(R/'WIP_ANCESTOR_DISPOSITIONS.json').write_text(json.dumps({'base_sha':B,'endpoint_sha':W,'entries':anc},indent=2)+'\n')
archive=pathlib.Path('/tmp/s3-paused-20261129'); saved=[]
for f in sorted(archive.glob('s3-all105*.py')):
 target=R/'historical_helpers'/f.name;target.parent.mkdir(exist_ok=True);shutil.copyfile(f,target)
 saved.append({'path':str(target),'sha256':sha(f.read_bytes()),'status':'HISTORICAL_NOT_EXECUTED','purpose':'Preserve exact prior transformations for review, not an executable continuation plan'})
for f in sorted((archive/'exact-source-inputs').glob('*')):
 if f.is_file():
  targets=list(pathlib.Path('docs/d2/v2').rglob(f.name));same=[str(t) for t in targets if t.read_bytes()==f.read_bytes()]
  if not same:
   t=R/'historical_source_inputs'/f.name;t.parent.mkdir(exist_ok=True);shutil.copyfile(f,t);same=[str(t)]
  saved.append({'original_path':str(f),'sha256':sha(f.read_bytes()),'preserved_paths':same,'status':'SOURCE_ONLY_NOT_NEW_QUALIFICATION'})
(R/'PRESERVED_ARCHIVE_INPUTS.json').write_text(json.dumps({'local_archive':str(archive),'missing_unique_helpers':[],'materials':saved},indent=2)+'\n')
print('file dispositions',len(rows),'ancestor entries',len(anc),'preserved materials',len(saved))
