from pathlib import Path
import json,csv,re
r=Path('docs/d2/v2');p=r/'09_DATA.md';s=p.read_text()
for entity,fields in {'resource_control_attempt':['binding_version','binding_epoch','credential_epoch'],'resource_control_evidence':['binding_epoch','credential_epoch']}.items():
 pat=r'CREATE TABLE '+entity+r' \(.*?\n\);';m=re.search(pat,s,re.S);body=m[0]
 for field in fields:
  body,n=re.subn(r'(^\s*'+field+r') text\b',r'\1 bigint',body,flags=re.M);assert n==1
 s=s[:m.start()]+body+s[m.end():]
m=re.search(r'CREATE TABLE moderation_fact \(.*?\n\);',s,re.S);body=m[0].replace('\n);',',\n telegram_is_bot boolean\n);');s=s[:m.start()]+body+s[m.end():]
assert 'CREATE TABLE analytics_projection_head (' not in s
s+='''

## D2-RESUME-01 product source consistency

The following design DDL completes the preserved analytics source revision index. This is a specification, not an executed migration. Head creation is part of project.create's Community transaction, even for an empty cohort; existing data requires a proved schema-activation capture boundary, never an inferred historic answer count. Each actual input correction/deletion/retention change updates the head in its own source transaction. Reads and replay without source changes do not write the head.

```sql
CREATE TABLE analytics_projection_head (
 id text NOT NULL PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
 tenant_id text NOT NULL CHECK (length(tenant_id) BETWEEN 1 AND 128),
 community_id text NOT NULL CHECK (length(community_id) BETWEEN 1 AND 128),
 capture_start timestamptz NOT NULL CHECK (isfinite(capture_start)),
 purge_before timestamptz NOT NULL CHECK (isfinite(purge_before)),
 last_source_audit_id text NOT NULL CHECK (length(last_source_audit_id) BETWEEN 1 AND 128),
 CHECK (capture_start<=purge_before),
 CHECK (created_at<=updated_at),
 UNIQUE (tenant_id,community_id),
 FOREIGN KEY (community_id) REFERENCES community(id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY (last_source_audit_id) REFERENCES audit_event(id) DEFERRABLE INITIALLY DEFERRED
);
ALTER TABLE session ADD CONSTRAINT session_clock_order CHECK (created_at<=last_activity_at AND last_activity_at<=hard_expires_at AND expires_at<=hard_expires_at);
ALTER TABLE session ADD CONSTRAINT session_hashes_shape CHECK (access_token_hash ~ '^[0-9a-f]{64}$' AND refresh_token_hash ~ '^[0-9a-f]{64}$');
ALTER TABLE session_refresh_use ADD CONSTRAINT refresh_hash_shape CHECK (token_hash ~ '^[0-9a-f]{64}$');
ALTER TABLE export_download_receipt ADD CONSTRAINT export_receipt_digest CHECK (artifact_sha256 ~ '^[0-9a-f]{64}$');
ALTER TABLE export_download_receipt ADD CONSTRAINT export_receipt_clock CHECK (created_at<expires_at AND (redeemed_at IS NULL OR (created_at<=redeemed_at AND redeemed_at<expires_at)));
ALTER TABLE export_job ADD CONSTRAINT export_ready_artifact CHECK (state<>'READY' OR (artifact_ref IS NOT NULL AND artifact_sha256 IS NOT NULL AND expires_at IS NOT NULL));
ALTER TABLE export_job ADD CONSTRAINT export_failed_reason CHECK (state<>'FAILED' OR failure_code IS NOT NULL);
ALTER TABLE attribution_touch ADD CONSTRAINT attribution_campaign_pair CHECK ((campaign_id IS NULL)=(campaign_revision IS NULL));
```

The immutable attribution observation (route, campaign revision, acceptance time, membership episode) remains distinct from the mutable self-report projection. source.submit / correction changes self_report only from the validated stored source answer under the same Submission/Touch/Head transaction and CAS; source deletion erases that self-report under the privacy barrier and invalidates the head. These are audited value-component updates, not fabricated lifecycle transitions. Captured route evidence cannot be rewritten by an answer. A privacy cleanup may erase authorized sensitive values; it does not fabricate a new observed route or preserve an erased answer for analytics. Empty, unauthorized or suppression-limited reads do not disclose private head revisions.
'''
p.write_text(s)
p=r/'INTERNAL_PROTOCOLS.json';x=json.loads(p.read_text());touch=next(z for z in x['protocols']if z['entity']=='attribution_touch');touch['state_transitions']=['N/A_ATOMIC_VALUE_CAS'];touch['guard']='Immutable observation tuple on create under episode uniqueness; self_report is a mutable value component, not a duplicate append. Current scoped source.submit/correction validates same-owner Submission and changes only its self_report with version CAS; privacy deletion erases it under the current barrier. Observed invite/campaign/revision/membership episode/created_at remain immutable. '+touch['guard'];touch['coordinator']['root_commands']+=['CR-13.submission.correct.v1','CR-13.submission.delete.v1'];touch['coordinator']['producer_ports']+=['MOD04.submission.privacy.erase.v1'];touch['inputs']['expected_version']='Absent Touch create sentinel1; existing Touch self_report owner reads locked current Touch.version in the same Submission transaction, then CAS+1. Public source.submit expected_version belongs to Submission, not to a client-selected Touch.'
head=next(z for z in x['protocols']if z['entity']=='analytics_projection_head');head['coordinator']['root_commands'].insert(0,'CR-01.project.create.v1');head['coordinator']['producer_ports'].insert(0,'MOD01.community.create.analytics-head.v1');head['guard']+=' Initial empty Head is created in the project.create Community transaction with actual creation audit, capture_start=purge_before=Community.created_at, version1. Any preexisting Community uses a proved activation/backfill boundary; absent proof denies complete coverage claim.'
x['analytics_projection_protocol']['producer_chain'].insert(0,'Community project.create creates empty head and actual capture boundary before any input')
x['analytics_projection_protocol']['atomicity']+=' source.submit/correction also CAS-updates the exact episode Touch.self_report to the validated stored source answer; source deletion erases current self_report before head invalidation. Observed route tuple is immutable.'
p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
for fn in ['IP_TRANSITION_BINDINGS.csv','AUTOMATA_INVENTORY.csv']:
 p=r/fn;rows=list(csv.DictReader(p.open()))
 for z in rows:
  if z.get('entity',z.get('record_or_operation'))=='attribution_touch':
   if fn.startswith('IP_'):z.update(disposition='ATOMIC_VALUE_CAS',exact_reason='Immutable episode observation tuple plus same-TX Submission self_report projection CAS and privacy erasure; no independent lifecycle',writer_actions='CR-04.onboarding.start.v1;CR-05.source.submit.v1;CR-13.submission.correct.v1;CR-13.submission.delete.v1')
   else:z['non_machine_reason']='Immutable observation tuple, mutable self_report projection CAS in exact Submission owner transaction; no independent lifecycle'
 with p.open('w',newline='')as f:w=csv.DictWriter(f,list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)
print('DDL head/bot/numeric coherence and attribution value-component joins updated')
