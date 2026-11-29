from pathlib import Path
import json,copy
O=Path('docs/d2/v2/evidence/streams/stream-3/resume-01');good={'configured':True,'authorized_config':True,'deployment_matches':True,'community_matches':True,'existing':False,'digest_equal':True,'content_equal':True,'selected_current_config':False,'selected_ref_digest':True,'own_ready':False,'own_applied_current':True,'own_release_mode_current':True,'heartbeat_age':0,'effective':True,'route_matches':True,'input_valid':True,'original_config_version':1,'current_config_version':1}
cases=[]
def add(name,patch,state,usable):cases.append({'case':name,'input':dict(good,**patch),'expected':{'state':state,'usable':usable,'config_version':1}})
add('fresh inert candidate',{},'STAGED',False)
active={'selected_current_config':True,'own_ready':True}
add('fresh selected current own READY',active,'ACTIVE',True)
add('another READY process cannot substitute',dict(active,own_ready=False),'STAGED',False)
add('same key replay not current',{'existing':True},'UNCHANGED',False)
add('same bytes selected by later approved config',dict(active,existing=True,current_config_version=2),'UNCHANGED',True)
for name,patch in [('forged equal digest different canonical bytes',{'existing':True,'content_equal':False}),('same key changed digest',{'existing':True,'digest_equal':False})]:add(name,patch,'CONFLICT',False)
for key in ['authorized_config','deployment_matches','community_matches','input_valid']:add('reject '+key,{key:False},'DENIED',False)
for key in ['selected_ref_digest','own_applied_current','own_release_mode_current','effective']:
 add('current gate '+key,dict(active,**{key:False}),'STAGED',False)
add('stale own heartbeat',dict(active,heartbeat_age=31),'STAGED',False)
add('no trusted observed route',dict(active,route_matches=False),'ACTIVE',False)
mapping={'revision':1,'tenant_id':'tenant1','community_id':'community1','effective_at':'2026-11-29T12:00:00Z','routes':[{'route_fingerprint':'a'*64,'route_id':'route1','campaign_id':'campaign1'}]}
record={'deployment_id':'deployment1','tenant_id':'tenant1','community_id':'community1','revision':1,'digest':'b'*64,'mapping':mapping,'config_version':1,'created_at':'2026-11-29T12:00:00Z'}
(O/'CAMPAIGN_FINITE_CASES.json').write_text(json.dumps({'semantic_source_sha':'8a9427856dc5ded821d5bd3460635331a5e9a437','source_path':'docs/d2/v2/OPERATIONAL_STORAGE.md','cases':cases,'record_fixture':record,'publish_request_fixture':{'configuration_version':1,'configuration_sha256':'c'*64,'mapping_sha256':'b'*64,'mapping':mapping},'consumer_cases':[{'case':'mapping absent','configured':False,'input_valid':False,'expected':'UNKNOWN_PAIR'},{'case':'configured invalid closes admission','configured':True,'input_valid':False,'expected':'DENY_SOURCE_ADMISSION'}],'boundary':'Synthetic hashes are placeholders, not a claimed RFC8785/crypto execution. Fixed ConfigApply authority remains dependent on S4 exact security source. No product/runtime/SQL.'},indent=2)+'\n')
