"""Finite documentary Registry boundary controls; no handlers or secrets."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--root',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--source-sha',required=True)
a=p.parse_args()
inputs=['COMMAND_CATALOG.json','schemas/registry-descriptor.schema.json']
raw={n:(a.root/n).read_bytes() for n in inputs}
catalog=json.loads(raw[inputs[0]])
schema=json.loads(raw[inputs[1]])
Draft202012Validator.check_schema(schema)
validator=Draft202012Validator(schema)
ids=['CR-01.custody.intake.v1','CR-01.resource.control.verify.v1']
ops={o['id']:o for o in catalog['operations']}
descriptors=[ops[i]['registry_descriptor'] for i in ids]
cases=[]
def check(name,value,expected):
    cases.append({'case':name,'expected':expected,'actual':validator.is_valid(value)})
for i,d in enumerate(descriptors):
    check(ids[i]+':selected-policy',d,True)
    wrong=copy.deepcopy(d);wrong['secret_intake_policy']=copy.deepcopy(descriptors[1-i]['secret_intake_policy'])
    check(ids[i]+':foreign-policy',wrong,False)
    wrong=copy.deepcopy(d);wrong['dispatch_lane']='NORMAL'
    check(ids[i]+':normal-lane',wrong,False)
    wrong=copy.deepcopy(d);del wrong['secret_intake_policy']
    check(ids[i]+':missing-policy',wrong,False)
    wrong=copy.deepcopy(d);wrong['command_id']='CR-01.project.read.v1'
    check(ids[i]+':unallowlisted-child',wrong,False)
selected={o['id'] for o in catalog['operations'] if o.get('registry_descriptor',{}).get('dispatch_lane')=='SECRET_INTAKE'}
failures=[c for c in cases if c['expected']!=c['actual']]
if selected!=set(ids):
    failures.append({'kind':'EXACT_LANE_CHILD_SET','actual':sorted(selected),'expected':ids})
result={'source_commit_label':a.source_sha,'source_label_verified_by_this_checker':False,
        'input_sha256':{n:hashlib.sha256(b).hexdigest() for n,b in raw.items()},
        'scope':'TWO_EXACT_DESCRIPTOR_SCHEMA_POSITIVES_AND_EIGHT_NEGATIVES',
        'cases':cases,'failures':failures,'runtime':'NOT_RUN',
        'limits':'Checks schema acceptance and exact child set only, not actual parser/redaction/sealing/authority implementation.'}
a.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'cases':len(cases),'failures':len(failures),'runtime':'NOT_RUN'}))
raise SystemExit(bool(failures))
