import pathlib,json,csv,re,copy
R=pathlib.Path('/tmp/d2-r1-s3/docs/d2/v2');load=lambda n:json.loads((R/n).read_text());rows=list(csv.DictReader(open(R/'DATA_DICTIONARY.csv')))
def save(n,x):(R/n).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
def table(entity):
 props=load('schemas/'+entity+'.entity.schema.json')['properties'];cols=[]
 for row in [x for x in rows if x['entity']==entity]:
  k=row['field'];sql=row['sql_type'];shape=props[k];q=next((v for v in shape.get('anyOf',[])if v.get('type')!='null'),shape);nullable=row['nullable'].lower()=='true';line=' '+k+' '+sql+(''if nullable else' NOT NULL')+(' PRIMARY KEY'if k=='id'else'')
  vals=q.get('enum',[q['const']]if 'const'in q else None)
  if vals is not None:
   def lit(v):return "'"+v.replace("'","''")+"'"if isinstance(v,str)else str(v).lower()
   line+=' CHECK ('+k+' IN ('+','.join(lit(v)for v in vals)+'))'
  if q.get('minimum')is not None:line+=f" CHECK ({k}>={q['minimum']})"
  if q.get('maximum')is not None:line+=f" CHECK ({k}<={q['maximum']})"
  if sql=='timestamptz':line+=f' CHECK ({k} IS NULL OR isfinite({k}))'
  elif q.get('maxLength')is not None:line+=f" CHECK ({k} IS NULL OR length({k})<={q['maxLength']})"
  cols.append(line)
 return 'CREATE TABLE '+entity+' (\n'+',\n'.join(cols)+'\n);'
p=R/'09_DATA.md';s=p.read_text();changed=['session','session_refresh_use','onboarding_submission','attribution_touch','ticket_message','admission_space_grant','handle_reservation','export_job','export_download_receipt']
for e in changed:
 pattern=r'CREATE TABLE '+re.escape(e)+r' \(.*?\n\);'
 if re.search(pattern,s,re.S):s=re.sub(pattern,lambda m:table(e),s,count=1,flags=re.S)
 else:s+='\n\n```sql\n'+table(e)+'\n```\n'
s+='''

## Current all105 exact source keys and private data

ALL105_SOURCE_RECONCILIATION.md and exact owner protocols define the new source/transform/read/phase guards. Current product counts derive bytes; operational source inputs remain SOURCE_INPUT_INVENTORY/STORAGE, OP/COLD realms separate. No SQL executed. Closed nested JSONB is validated by named owner schema, not arbitrary client replacement. Auth hashes and session-refresh ledger are SECURITY_PRIVATE and excluded from exports/logs/public read DTOs. Receipt consumption never proves delivered export bytes.

```sql
CREATE UNIQUE INDEX session_refresh_generation_once ON session_refresh_use(session_id,generation);
CREATE UNIQUE INDEX session_refresh_hash_once ON session_refresh_use(hash_key_version,token_hash);
ALTER TABLE session_refresh_use ADD FOREIGN KEY(session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE session_refresh_use ADD CONSTRAINT refresh_use_scope_xor CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
CREATE UNIQUE INDEX admission_episode_once ON onboarding_submission(membership_id,entry_generation);
CREATE UNIQUE INDEX attribution_episode_once ON attribution_touch(membership_id,entry_generation);
ALTER TABLE onboarding_submission ADD FOREIGN KEY(reused_from_submission_id) REFERENCES onboarding_submission(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE attribution_touch ADD FOREIGN KEY(membership_id) REFERENCES community_membership(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD FOREIGN KEY(export_job_id) REFERENCES export_job(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD FOREIGN KEY(session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD CONSTRAINT download_redeemed_time CHECK ((state='REDEEMED' AND redeemed_at IS NOT NULL) OR (state<>'REDEEMED' AND redeemed_at IS NULL));
```

Same-tenant/subject/Community/episode, current target owner, exact immutable predecessor and current privacy/fence predicates additionally checked by named owner in same transaction; FK alone does not authorize cross-owner action. Existing source rows require explicit verified backfill/quarantine before any future migration; no guessed epoch, ancestry, active owner or grant is seeded. Session authentication uses actual private source/epochs and credential generation; initial bootstrap authority remains separate300s despite8h bounded restricted authentication. Reentry is LEFT->PENDING and receipt completion, never inferred external membership or automatic grant.
''';p.write_text(s)
# Current new public child procedure joins and exact current state enums.
p=R/'AUTOMATA_INVENTORY.csv';aa=list(csv.DictReader(open(p)));ids={x['record_or_operation']for x in aa};st=list(csv.DictReader(open(R/'STATE_TRANSITIONS.csv')));cat=load('COMMAND_CATALOG.json')
for o in cat['operations']:
 if o['id']in ids:continue
 ts=[x for x in st if x['action']==o['id']];row=copy.deepcopy(aa[0]);row.update(record_or_operation=o['id'],kind='OPERATION',machine=';'.join(dict.fromkeys(x['machine']for x in ts))or'NO_SEPARATE_MACHINE',states='',transitions=';'.join(x['transition_id']for x in ts),non_machine_reason=''if ts else'Exact typed read/coordinator, no artificial lifecycle',authority='Exact current descriptor/source owner, no client authority');aa.append(row)
with open(p,'w',newline='')as f:w=csv.DictWriter(f,list(aa[0]),lineterminator='\n');w.writeheader();w.writerows(aa)
# All new exact root actions are present in owner/mutation/proof/idempotency/audit coordinators.
p=R/'INTERNAL_PROTOCOLS.json';x=load('INTERNAL_PROTOCOLS.json');mapping={'export_job':['CR-13.export.download.issue.v1'],'mutation_receipt':['CR-13.export.download.issue.v1','CR-01.settings.update.v1'],'step_up_proof':['CR-13.export.download.issue.v1','CR-01.settings.update.v1'],'idempotency_record':['CR-13.export.download.issue.v1'],'audit_event':['CR-13.export.download.issue.v1'],'session_refresh_use':['CR-02.session.refresh.v1']}
for q in x['protocols']:
 if q['entity']not in mapping:continue
 q['coordinator']['root_commands']=list(dict.fromkeys(q['coordinator']['root_commands']+mapping[q['entity']]));q['coordinator']['producer_ports']=list(dict.fromkeys(q['coordinator']['producer_ports']+(['COORD-export-download-receipt.v1']if 'CR-13.export.download.issue.v1'in mapping[q['entity']]else['MOD02.session.refresh.v1'])))
save('INTERNAL_PROTOCOLS.json',x)
# Typed source result versions for additional disjoint target branches, not generic TenantCAS.
cat=load('COMMAND_CATALOG.json');by={o['id']:o for o in cat['operations']}
by['CR-01.settings.update.v1'].setdefault('branch_contracts',{})['DETECTOR_EXCEPTIONS']='settings.configure+rule.publish, fresh proof/approval, target ACTIVE DetectorPolicy expected_version/version+1, not Tenant/Community version; fixed defaults unchanged.'
by['CR-01.settings.update.v1']['postcondition']['all105_target_branch']={'intent':'DETECTOR_EXCEPTIONS','target':'DetectorPolicy','result_pointer':'/result/version','rule':'locked expected_version+1; no Tenant/Community implicit increment'}
by['CR-04.onboarding.start.v1']['allowed_state']='Initial own admission or current same episode; explicit REUSED_FORM submitted receipt only from actual confirmed reentry/policy/source ancestry, never a generic no-current-submission condition'
by['CR-13.export.download.issue.v1']['allowed_state']='Own ExportJob READY/unexpired/current policy; same current Session and privacy, no arbitrary artifact path'
save('COMMAND_CATALOG.json',cat)
print('canonical product tables',len({x['entity']for x in rows}),'fields',len(rows),'public',len(cat['operations']))
