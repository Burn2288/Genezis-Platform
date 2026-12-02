import pathlib,json,sys,csv
h=pathlib.Path(__file__).resolve().parents[2]
from jsonschema import Draft202012Validator
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
b=h;errors=[];schemas={}
for p in (b/"schemas").glob("*.json"):
 s=json.loads(p.read_text(encoding="utf-8-sig"));Draft202012Validator.check_schema(s);schemas[p.name]=s
reg=Registry().with_resources([(k,Resource.from_contents(v,default_specification=DRAFT202012)) for k,v in schemas.items()])
ops=json.loads((b/"COMMAND_CATALOG.json").read_text(encoding="utf-8-sig"))["operations"]
ids={o["id"] for o in ops}; stats={"schemas":len(schemas),"operations":len(ops),"valid":0,"invalid":0,"state_assertions":0}
def resolve(ref):
 name,_,fragment=ref.partition("#");s=schemas[pathlib.PurePosixPath(name).name]
 for k in fragment.strip("/").split("/") if fragment else []:s=s[k.replace("~1","/").replace("~0","~")]
 return s
for o in ops:
 for part in ["request","result","error"]:
  try:
   v=Draft202012Validator(resolve(o[part+"_schema"]),registry=reg)
   e=list(v.iter_errors(o["examples"]["valid_"+part]))
   if e:errors.append([o["id"],part,[x.message for x in e][:3]])
   else:stats["valid"]+=1
   if part=="request":
    n=o["examples"]["schema_invalid"]["value"]
    if list(v.iter_errors(n)):stats["invalid"]+=1
    else:errors.append([o["id"],"negative accepted"])
  except Exception as e:errors.append([o["id"],part,str(e)])
expected={"CR-02.session.revoke.v1":"REVOKED","CR-01.binding.disconnect.v1":"DISABLED","CR-08.grant.revoke.v1":"REVOKED","CR-08.grant.expire.v1":"EXPIRED","CR-09.rule.disable.v1":"DISABLED","CR-12.capability.revoke.v1":"REVOKED","CR-15.profile.delete.v1":"DELETION_PENDING"}
for o in ops:
 if o["id"] not in expected:continue
 result=o["examples"]["valid_result"]["result"];request=o["examples"]["valid_request"]
 assert result["state"]==expected[o["id"]],o["id"]
 if "version" in result:assert result["version"]==request["expected_version"]+1,o["id"]
 stats["state_assertions"]+=1
print(json.dumps({"stats":stats,"errors":errors},indent=2,ensure_ascii=False))
sys.exit(bool(errors))
