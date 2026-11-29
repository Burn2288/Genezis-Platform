"""Reconcile every source-review row with exact current literal writer bytes."""
from pathlib import Path
import json,csv,collections,hashlib,sys
r=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2');e=r/'evidence/streams/stream-3';source=list(csv.DictReader((e/'POSTB_SOURCE_ASSIGNMENTS_72a3b22.csv').open()));findings=list(csv.DictReader((e/'POSTB_SOURCE_FINDINGS_72a3b22.csv').open()));base=json.loads((e/'POSTB_ASSIGNMENT_BASELINE.json').read_text())['assignments'];ipfile=r/'INTERNAL_PROTOCOLS.json';ips={p['protocol_id']:p for p in json.loads(ipfile.read_text())['protocols']};errors=[];merged={}
for file,count in [('POSTB_ASSIGNMENTS_DATA.csv',65),('POSTB_ASSIGNMENTS_CONTRACTS.csv',64),('POSTB_ASSIGNMENTS_STATES.csv',64)]:
 rows=list(csv.DictReader((e/file).open()))
 if len(rows)!=count:errors.append([file,'row count',len(rows),count])
 for x in rows:
  if x['field_id'] in merged:errors.append([x['field_id'],'duplicate disposition'])
  merged[x['field_id']]=dict(x,review_file=file)
if set(merged)!={x['field_id'] for x in source}:errors.append(['assignment FIELD-ID coverage mismatch'])
overrides={x['field_id']:x for x in json.loads((e/'PERSONAL_SOURCE_ASSIGNMENT_OVERRIDES.json').read_text())['overrides']}
for fid,x in overrides.items():
 assert merged[fid]['current_assignment']==x['historical_assignment']
 merged[fid].update({k:x[k] for k in ['current_assignment','controlling_source','rationale','disposition']})
result=[]
for old in source:
 x=merged[old['field_id']];entity,field=old['entity_field'].split('.',1);p=ips[old['protocol_id']];w=next(w for w in p['writes'] if w['field']==field)
 if x['entity_field']!=old['entity_field'] or x['protocol_id']!=old['protocol_id']:errors.append([x['field_id'],'identity drift'])
 if x['current_assignment']!=w['assignment']:errors.append([x['field_id'],'reported assignment not current literal'])
 if not x['controlling_source'] or not x['rationale']:errors.append([x['field_id'],'missing source rationale'])
 if 'REQUIRES_CORRECTION' in x['disposition'] or 'PENDING' in x['disposition'] or 'TODO' in x['disposition']:errors.append([x['field_id'],'unfinished disposition',x['disposition']])
 result.append(dict(x,original_source_review_disposition=old['disposition'],original_assignment=old['actual_assignment'],postB_baseline_assignment=base[x['field_id']],changed_in_this_patch=base[x['field_id']]!=w['assignment'],current_schema_pointer=w['schema_pointer']))
fieldnames=list(result[0])
with (e/'POSTB_ASSIGNMENTS_CURRENT_193.csv').open('w',newline='') as f:
 writer=csv.DictWriter(f,fieldnames=fieldnames,lineterminator='\n');writer.writeheader();writer.writerows(result)
fd=list(csv.DictReader((e/'POSTB_FINDINGS_DISPOSITION.csv').open()));idcol=next(k for k in ['finding_id','id'] if k in fd[0]);expected={x['finding_id'] for x in findings}
if len(fd)!=12 or {x[idcol] for x in fd}!=expected:errors.append(['twelve-finding coverage mismatch'])
for x in fd:
 if not any(x.get(k) for k in ['current_source','current_evidence','evidence']):errors.append([x[idcol],'no current evidence'])
rootbytes=(r/'decisions/CE-R1-CUSTODY-01.md').read_bytes()
report={'scope':'EXACT_CURRENT_SOURCE_REVIEW_12_FINDINGS_193_ASSIGNMENTS_NOT_RUNTIME','root_authority':'5ab1c8abdded9347c9df9afc81d1693b2ea48848','s5_review':'72a3b22c875ca9cb9267df55b41933c11cbd9eb6','assignment_rows':len(result),'finding_rows':len(fd),'assignment_dispositions':dict(collections.Counter(x['disposition'] for x in result)),'literal_changed_since_postB':sum(x['changed_in_this_patch'] for x in result),'literal_unchanged_substantiated':sum(not x['changed_in_this_patch'] for x in result),'current_writer_sha256':hashlib.sha256(ipfile.read_bytes()).hexdigest(),'root_custody_ADR_sha256':hashlib.sha256(rootbytes).hexdigest(),'errors':errors,'limit':'Review pattern matches are not automatically defects. Changed literal wording may clarify existing sources; no193-defect claim or runtime execution/independent D2 PASS.'}
(e/'POSTB_SOURCE_REVIEW_CHECKS.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(json.dumps(report,ensure_ascii=False));raise SystemExit(bool(errors))
