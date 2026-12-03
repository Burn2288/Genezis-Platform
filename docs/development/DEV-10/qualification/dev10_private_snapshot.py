"""Private in-process native snapshot utility, NOT a criterion/native validator.
Only fixed isolated schema/table queries; never persist/format DB values or argv.
Actual PG execution and authoritative case validation are not qualified here.
"""
import sys;sys.dont_write_bytecode=True
import re,subprocess
from reporting import loads,require
TABLES=('internal_identity','provider_binding','session','session_refresh_use','identity_reservation','current_epochs','bootstrap_consume','session_receipt','session_audit')

def query():
 pairs=[]
 for table in TABLES:pairs.extend(["'"+table+"'","(SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text),'[]'::jsonb) FROM dev10_identity."+table+' t)'])
 return ('SELECT jsonb_build_object('+','.join(pairs)+')::text;').encode()

def decode_private(raw):
 try:
  value=loads(raw,max_bytes=32*1024*1024)
  require(type(value)is dict and set(value)==set(TABLES),'PRIVATE_SNAPSHOT')
  for rows in value.values():require(type(rows)is list and all(type(row)is dict for row in rows),'PRIVATE_SNAPSHOT')
  return value
 except Exception:raise ValueError('PRIVATE_SNAPSHOT_REJECTED')from None

def capture(container):
 # Fixed isolated provisioning transport, not a configurable production reader.
 # No credentials on argv; no public recorder, stdout/stderr/path/snapshot files.
 require(type(container)is str and re.fullmatch(r's5-dev10-pg-[a-z0-9-]{1,48}',container)is not None,'ISOLATED_CONTAINER')
 argv=['docker','exec','-i',container,'psql','-h','127.0.0.1','-U','postgres','-X','-v','ON_ERROR_STOP=1','-At']
 try:
  p=subprocess.run(argv,input=query(),capture_output=True,timeout=30)
  require(p.returncode==0,'SNAPSHOT_QUERY')
  return decode_private(p.stdout)
 except Exception:raise ValueError('PRIVATE_SNAPSHOT_CAPTURE_FAILED')from None

def compare_private(before,after):
 # Values may contain credential verifiers/provider subjects. Compare full rows
 # only in memory. Public facts contain fixed table labels and counts/equality.
 require(type(before)is dict and type(after)is dict and set(before)==set(after)==set(TABLES),'PRIVATE_SNAPSHOT')
 facts=[]
 for table in TABLES:
  a,b=before[table],after[table]
  require(type(a)is list and type(b)is list and all(type(r)is dict for r in a+b),'PRIVATE_SNAPSHOT')
  # PostgreSQL query canonicalizes row order; preserve every column in equality.
  facts.append(dict(table=table,before_count=len(a),after_count=len(b),full_rows_equal=a==b))
 return dict(schema='DEV10_SNAPSHOT_COMPARISON_FACTS_V1',tables=facts,all_tables_equal=all(v['full_rows_equal']for v in facts),semantic_qualification='NOT_PERFORMED_BY_COMPARISON_UTILITY')
