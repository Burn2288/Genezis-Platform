import json,csv,copy,pathlib
R=pathlib.Path('/tmp/d2-r1-s3/docs/d2/v2');S=R/'schemas';E=R/'evidence/streams/stream-3';D='https://json-schema.org/draft/2020-12/schema'
def load(p):return json.loads((R/p).read_text())
def save(p,x):(R/p).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
def obj(p,req=None):return {'type':'object','properties':p,'required':list(p)if req is None else req,'additionalProperties':False}
def en(*x):return {'enum':list(x)}
def nul(x):return {'anyOf':[copy.deepcopy(x),{'type':'null'}]}
I={'type':'string','minLength':1,'maxLength':128};V={'type':'integer','minimum':1};N={'type':'integer','minimum':0};T={'type':'string','format':'date-time','pattern':'Z$'};B={'type':'boolean'};H={'type':'string','pattern':'^[0-9a-f]{64}$'}
cat=load('COMMAND_CATALOG.json');ops={o['id']:o for o in cat['operations']};ipfile=load('INTERNAL_PROTOCOLS.json');ips={p['entity']:p for p in ipfile['protocols']};rows=list(csv.DictReader(open(R/'DATA_DICTIONARY.csv')))
def assign(entity,field,text):
 w=next(w for w in ips[entity]['writes']if w['field']==field);w['assignment']=text
 for row in rows:
  if row['entity']==entity and row['field']==field:row['purpose']=text
 return w
def extend(entity,field,shape,source,sql=None):
 p='schemas/'+entity+'.entity.schema.json';s=load(p);s['properties'][field]=shape
 if field not in s['required']:s['required'].append(field)
 save(p,s)
 w=next((w for w in ips[entity]['writes']if w['field']==field),None)
 if w is None:
  q=next((q for q in shape.get('anyOf',[])if q.get('type')!='null'),shape);sql=sql or ('jsonb'if q.get('type')in ['array','object']else'bigint'if q.get('type')=='integer'else'timestamptz'if q.get('format')=='date-time'else'boolean'if q.get('type')=='boolean'else'text');nullable=any(a.get('type')=='null'for a in shape.get('anyOf',[]));ptr=f'schemas/{entity}.entity.schema.json#/properties/{field}';w={'field':field,'schema_pointer':ptr,'sql_type':sql,'nullable':nullable,'assignment':source};ips[entity]['writes'].append(w);row=copy.deepcopy(rows[0]);row.update(entity=entity,field=field,sql_type=sql,nullable=str(nullable),owner_module=ips[entity]['owner_module'],protocol_id=ips[entity]['protocol_id'],schema_pointer=ptr,purpose=source,transition='ALL105_SOURCE_RECONCILIATION');rows.append(row)
 assign(entity,field,source)
def patchop(id,fn):
 p='schemas/'+id+'.schema.json';s=load(p);fn(s);save(p,s)
def note(id,text):ops[id]['all105_source_semantics']=text
changed=set()
def finish():
 for p in ipfile['protocols']:
  p['inputs']['source_records']=[w['assignment']for w in p['writes']]
  schema=load(p['request_schema'].split('#')[0]);props=schema['$defs']['request']['properties']['source_records'];old=props['properties'];out={}
  for w in p['writes']:
   out[w['field']]=old.get(w['field'],obj({'source_value':{'$ref':p['entity']+'.entity.schema.json#/properties/'+w['field']},'authority_record_id':nul(I),'authority_record_version':nul(V),'observed_at':T}))
   out[w['field']]['description']='Trusted owner computes: '+w['assignment']
  props['properties']=out;props['required']=list(out);schema['$defs']['result']['properties']['write_set']={'$ref':p['entity']+'.entity.schema.json'};save(p['request_schema'].split('#')[0],schema)
 save('COMMAND_CATALOG.json',cat);save('INTERNAL_PROTOCOLS.json',ipfile)
 with open(R/'DATA_DICTIONARY.csv','w',newline='')as f:w=csv.DictWriter(f,list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)

def newentity(entity,properties,assignments,owner='MOD-02',template='session',actions=None):
 common={k:copy.deepcopy(load('schemas/session.entity.schema.json')['properties'][k])for k in ['id','version','created_at','updated_at']};schema={'$schema':D,'$id':entity+'.entity.schema.json'}|obj(common|properties);save('schemas/'+entity+'.entity.schema.json',schema)
 p=copy.deepcopy(ips[template]);p.update(entity=entity,protocol_id='IP-'+entity.replace('_','-')+'.write.v1',owner_module=owner,writes=[],state_transitions=['N/A_IMMUTABLE_APPEND']);p['coordinator'].update(coordinator_id='COORD-'+entity.replace('_','-')+'.v1',calls_writer=p['protocol_id'],allowed_actions=actions or [],root_commands=actions or [],producer_ports=[]);p['callers']=[p['coordinator']['coordinator_id']];ipfile['protocols'].append(p);ips[entity]=p
 tmp=load(ips[template]['request_schema'].split('#')[0]);tmp['$id']=p['protocol_id']+'.schema.json';pr=tmp['$defs']['request']['properties'];pr['procedure_id']={'const':p['protocol_id']};pr['caller_id']={'enum':p['callers']};pr['old_target']=nul({'$ref':entity+'.entity.schema.json'});pr['source_records']=obj({});tmp['$defs']['result']['properties']['procedure_id']={'const':p['protocol_id']};tmp['$defs']['result']['properties']['write_set']={'$ref':entity+'.entity.schema.json'}
 for kind in ['request','result','error']:p[kind+'_schema']='schemas/'+p['protocol_id']+'.schema.json#/$defs/'+kind
 p['coordinator'].update(input_schema=p['request_schema'],output_schema=p['result_schema']);save(p['request_schema'].split('#')[0],tmp)
 defaults={'id':'CSPRNG server allocation once under immutable semantic unique key','version':'Immutable append version1; replay returns original, no update','created_at':'DB UTC immutable committed append instant','updated_at':'Equal immutable created_at'}
 for field,shape in schema['properties'].items():extend(entity,field,shape,assignments.get(field,defaults.get(field,'ERROR_MISSING_EXACT_SOURCE')))
 if any(w['assignment']=='ERROR_MISSING_EXACT_SOURCE'for w in p['writes']):raise ValueError('missing exact source '+entity)
 for fn in ['AUTOMATA_INVENTORY.csv','IP_TRANSITION_BINDINGS.csv']:
  aa=list(csv.DictReader(open(R/fn)));row=copy.deepcopy(aa[0])
  if fn.startswith('AUTOMATA'):row.update(record_or_operation=entity,kind='ENTITY',machine='NO_SEPARATE_MACHINE',states='',transitions='',non_machine_reason='Immutable appended private auth/download record; exact typed owner protocol/semantic key, no fake lifecycle',authority='Fixed current owner, never HTTP whole-record replacement')
  else:row.update(protocol_id=p['protocol_id'],entity=entity,disposition='IMMUTABLE_APPEND',transition_ids='',writer_actions=';'.join(actions or []),exact_reason='Explicit private immutable source/unique append, not a product lifecycle machine',schema=p['request_schema'])
  aa.append(row)
  with open(R/fn,'w',newline='')as f:w=csv.DictWriter(f,list(aa[0]),lineterminator='\n');w.writeheader();w.writerows(aa)
