"""D10-INT03 report-only public copies. Never run product/tests here.
Original private bytes are backed up outside the repository with mode0600.
Public copies explicitly are NOT original raw evidence; run pins/exits stay intact.
"""
import collections,hashlib,json,pathlib,re,sys
TAG='D10-INT03_PUBLIC_REDACTED_COPY_V1'
SENSITIVE={'access_token_hash','refresh_token_hash','token_hash','provider_subject','password','database_url','dsn','secret'}
TABLES={'internal_identity','provider_binding','session','session_refresh_use','identity_reservation','current_epochs','bootstrap_consume','session_receipt','session_audit'}
CRITICAL={'source','tree','binary_sha256','runtime_test_binary_sha256','exit','exit_code','nested_probe_exit','probe_exit','native_probe_exit','status','expected'}
def sha(raw):return hashlib.sha256(raw).hexdigest()
def dump(value):return (json.dumps(value,ensure_ascii=False,indent=2,sort_keys=True)+'\n').encode()
def sensitive_json(value):
 if isinstance(value,dict):return {k:('<PRIVATE_VALUE_REDACTED>' if k in SENSITIVE else sensitive_json(v)) for k,v in value.items()}
 if isinstance(value,list):return [sensitive_json(v) for v in value]
 return value

def critical(value,path=()):
 result={}
 if isinstance(value,dict):
  for k,v in value.items():
   if k in CRITICAL and isinstance(v,(str,int,float,bool,type(None))):result[path+(k,)]=v
   result.update(critical(v,path+(k,)))
 elif isinstance(value,list):
  for i,v in enumerate(value):result.update(critical(v,path+(i,)))
 return result

def public_copy(path,raw,all_raw):
 notice={'format':TAG,'role':'public_redacted_copy_not_original_raw','original_private_sha256':sha(raw),'original_private_byte_count':len(raw)}
 try: value=json.loads(raw)
 except (ValueError,UnicodeDecodeError):value=None
 if isinstance(value,dict) and TABLES.intersection(value) and all(isinstance(v,list) for v in value.values()):
  notice['table_counts']={k:len(v) for k,v in value.items()}
  states=collections.Counter(str(row.get('state')) for row in value.get('session',[]) if row.get('state') in {'ACTIVE','BOOTSTRAP','REVOKED'})
  notice['session_state_counts']=dict(states)
  before=all_raw.get(path.parent/'before.stdout')
  if before is not None:
   try:notice['private_full_snapshot_equal_to_before']=json.loads(before)==value
   except ValueError:pass
  return dump(notice),'private_full_snapshot_to_counts_equality'
 if path.name=='COMMANDS.json' and isinstance(value,list):
  safe=[]
  for entry in value:
   row={k:v for k,v in entry.items() if k!='argv'}
   argv=entry.get('argv',[])
   row.update({'argv':['<PRIVATE_ARGV_REDACTED>',pathlib.Path(str(argv[0])).name if argv else '<EMPTY>'],
               'private_argv_sha256':sha(json.dumps(argv,ensure_ascii=False,separators=(',',':')).encode()),'private_argv_hash_encoding':'UTF8 compact JSON array, ensure_ascii=false','public_copy_format':TAG})
   safe.append(row)
  assert critical(value)==critical(safe),'run status/exit changed'
  return dump(safe),'private_argv_to_safe_tool_label'
 if path.suffix=='.py':
  return ('# PUBLIC REDACTED COPY, NOT EXECUTABLE ORIGINAL RAW\n# '+TAG+'\n# Original private source SHA256: '+sha(raw)+'\n# Private provisioning details removed; see current safe stream-4/harness.\n').encode(),'private_historical_recorder_source_notice'
 if path.suffix in {'.stdout','.stderr','.txt'} and (path.suffix!='.txt' or path.name in {'stdout.txt','stderr.txt'}):
  text=raw.decode('utf-8',errors='replace')
  results=[]
  for name,state in re.findall(r'^test ([A-Za-z0-9_:]+) \.\.\. (ok|FAILED|ignored[^\n]*)$',text,re.M):
   results.append({'name':name,'result':'ignored' if state.startswith('ignored') else state})
  summaries=re.findall(r'^test result: (?:ok|FAILED)\.[^\n]*$',text,re.M)
  notice['test_results']=results;notice['verbatim_test_result_summaries']=summaries
  notice['fixed_program_markers']=re.findall(r'^DEV10_[A-Z0-9_]+$',text,re.M)
  notice['compiler_error_code_counts']=dict(collections.Counter(re.findall(r'error\[(E\d+)\]',text)))
  if path.name in {'audit-receipt-joins.stdout','final-joins.stdout','schema.stdout'}:
   notice['safe_numeric_or_ddl_markers']=[x for x in text.splitlines() if re.fullmatch(r'\d+|CREATE (?:SCHEMA|TABLE)|ALTER TABLE',x)]
  if path.name=='refresh-constraints.stdout':notice['expected_unique_constraints_observed']=all(s in text for s in ['UNIQUE (session_id, generation)','UNIQUE (hash_key_version, token_hash)'])
  return dump(notice),'private_diagnostic_to_fixed_summary'
 if value is not None:
  safe=sensitive_json(value)
  assert critical(value)==critical(safe),'run pins/exits/status changed'
  if safe!=value:return dump(safe),'explicit_private_json_values_redacted'
 return raw,'unchanged_safe_metadata'

def export(root,private,manifest):
 root=root.resolve();private=private.resolve();assert not private.is_relative_to(root)
 private.mkdir(parents=True,exist_ok=False,mode=0o700)
 files=[p for p in root.rglob('*') if p.is_file()]
 original={p:p.read_bytes() for p in files}
 entries=[]
 for p,raw in original.items():
  saved=private/p.relative_to(root);saved.parent.mkdir(parents=True,exist_ok=True,mode=0o700);saved.write_bytes(raw);saved.chmod(0o600)
  if p.name=='HASHES.json':continue
  updated,kind=public_copy(p,raw,original)
  if updated!=raw:p.write_bytes(updated)
  entries.append({'path':p.relative_to(root).as_posix(),'original_private_sha256':sha(raw),'public_sha256':sha(updated),'transformation':kind})
 # Existing checksum inventories now explicitly hash NEW PUBLIC bytes, not raw.
 for p,raw in original.items():
  if p.name!='HASHES.json':continue
  hashes={f.name:sha(f.read_bytes()) for f in p.parent.iterdir() if f.is_file() and f.name!='HASHES.json'}
  p.write_bytes(dump(hashes));entries.append({'path':p.relative_to(root).as_posix(),'original_private_sha256':sha(raw),'public_sha256':sha(p.read_bytes()),'transformation':'new_public_byte_hash_inventory'})
 result={'format':TAG,'reason':'D10-INT03','scope':'owned stream-4 diagnostics only','new_bytes_are_original_raw':False,
         'private_originals_preserved':True,'original_history_preserved_no_force_push':True,'product_reexecuted_for_redaction':False,
         'run_source_tree_binary_exits_and_SUCCESS_FAILED_preserved':True,'entries':entries}
 manifest.write_bytes(dump(result))
 return len(entries)
if __name__=='__main__':print('public diagnostic files processed:',export(pathlib.Path(sys.argv[1]),pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3])))
