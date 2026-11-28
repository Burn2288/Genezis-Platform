"""Append stable field IDs and refresh literal source bindings; no semantic PASS."""
import argparse,csv,json
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--matrix',type=Path,required=True);a=p.parse_args()
with a.matrix.open(newline='')as f: rows=list(csv.DictReader(f))
headers=list(rows[0]);extra=['qualification_source','qualification_dictionary','qualification_writer_assignment','qualification_writer_guard','qualification_transaction','qualification_state_refs','qualification_acceptance_labels','qualification_scope']
headers += [k for k in extra if k not in headers]
by_key={(r['entity'],r['field']):r for r in rows};next_id=max(int(r['field_acceptance_id'].split('-')[1])for r in rows)+1
with (a.root/'DATA_DICTIONARY.csv').open()as f:dictionary=list(csv.DictReader(f))
protocols={r['protocol_id']:r for r in json.loads((a.root/'INTERNAL_PROTOCOLS.json').read_text())['protocols']}
for index,d in enumerate(dictionary):
 key=(d['entity'],d['field']);r=by_key.get(key)
 if r is None:
  r={k:''for k in headers};r.update(field_acceptance_id=f'FIELD-{next_id:03}',entity=d['entity'],field=d['field'],schema_pointer=d['schema_pointer'],baseline_field_identity_preserved='APPENDED_NEW_FIELD_NO_BASELINE_REBIND');next_id+=1;rows.append(r);by_key[key]=r
 protocol=protocols[d['protocol_id']];write=next(w for w in protocol['writes']if w['field']==d['field']);schema_path,_,pointer=d['schema_pointer'].partition('#');obj=json.loads((a.root/schema_path).read_text())
 for item in pointer.lstrip('/').split('/'):obj=obj[item.replace('~1','/').replace('~0','~')]
 r.update(current_source_commit=a.source_sha,review_source=a.source_sha,actual_constraints=json.dumps(obj,separators=(',',':')),source_input=write['assignment'],source_authority=d['authority'],writer_operation=d['protocol_id'],writer_procedure=protocol.get('algorithm_reference',''),transition_ids=d['transition'],transaction_set=protocol['transaction'],current_protocol_assignment=write['assignment'],current_protocol_guard=protocol['guard'],current_protocol_request_ref=protocol['request_schema'],current_protocol_result_ref=protocol['result_schema'],current_retention_correction=d['correction_deletion'],qualification_source=a.source_sha,qualification_dictionary='DATA_DICTIONARY.csv#row='+str(index+2),qualification_writer_assignment=write['assignment'],qualification_writer_guard=protocol['guard'],qualification_transaction=protocol['transaction'],qualification_state_refs=d['transition'],qualification_acceptance_labels=d['acceptance'],qualification_scope='LITERAL_CURRENT_BINDING; semantic review and fixture report separate',verification_state='QUALIFICATION_CURRENT_FIXTURE_AND_SEMANTIC_REVIEW_PENDING')
for r in rows:
 if (r['entity'],r['field'])not in {(d['entity'],d['field'])for d in dictionary}:
  r.update(qualification_source=a.source_sha,qualification_scope='HISTORICAL_LITERAL_ID_PRESERVED_NOT_REBOUND',executed_schema_cases='0')
with a.matrix.open('w',newline='')as f:w=csv.DictWriter(f,fieldnames=headers,lineterminator='\n');w.writeheader();w.writerows(rows)
print(json.dumps({'current_fields':len(dictionary),'matrix_ids':len(rows),'next_id':next_id}))
