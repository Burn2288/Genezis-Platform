import pathlib,json,csv,re,sys,urllib.parse
b=pathlib.Path(__file__).resolve().parents[2];r=b.parents[2];errors=[];counts={"refs":0,"links":0,"anchors":0}
def load(p):return json.loads(p.read_text(encoding="utf-8-sig"))
def ptr(doc,frag):
 if not frag:return doc
 for key in urllib.parse.unquote(frag).lstrip("/").split("/"):doc=doc[int(key)] if isinstance(doc,list) else doc[key.replace("~1","/").replace("~0","~")]
 return doc
def walk(x,p):
 if isinstance(x,dict):
  if "$ref" in x:
   counts["refs"]+=1;ref=x["$ref"];name,_,frag=ref.partition("#")
   if name.startswith(("http:","https:")):errors.append(f"Remote ref {p.name}: {ref}")
   else:
    try:ptr(load((p.parent/name) if name else p),frag)
    except Exception as exc:errors.append(f"{p.name} {ref}: {exc}")
  for v in x.values():walk(v,p)
 elif isinstance(x,list):
  for v in x:walk(v,p)
for p in (b/"schemas").glob("*.json"):walk(load(p),p)
for p in b.rglob("*.md"):
 for raw in re.findall(r"\]\(([^()\s]+)\)",p.read_text(encoding="utf-8-sig")):
  if raw.startswith(("http:","https:","mailto:")):continue
  name,_,frag=raw.partition("#");target=(p.parent/urllib.parse.unquote(name)) if name else p
  counts["links"]+=1
  if not target.exists():errors.append(f"{p.relative_to(b)} -> {raw}");continue
  if frag and target.suffix==".md":
   counts["anchors"]+=1
   heads=re.findall(r"^#{1,6}\s+(.+)$",target.read_text(encoding="utf-8-sig"),re.M)
   slugs=[re.sub(r"[^\w\- ]","",re.sub(r"[*\x60]","",h).lower(),flags=re.UNICODE).replace(" ","-") for h in heads]
   decoded=urllib.parse.unquote(frag)
   if decoded not in slugs and not re.fullmatch(r"L\d+(?:-L?\d+)?",decoded):
    errors.append(f"Anchor {p.relative_to(b)} -> {raw}")
catalog=load(b/"COMMAND_CATALOG.json")["operations"];byid={o["id"]:o for o in catalog}
for file in ["UX_ACTIONS.csv","CAPABILITY_MATRIX.csv"]:
 rows=list(csv.DictReader((b/file).open(encoding="utf-8-sig",newline="")))
 counts[file]=len(rows)
 for row in rows:
  op=byid.get(row["operation_id"])
  if not op:errors.append("Unknown "+row["operation_id"]);continue
  if file=="UX_ACTIONS.csv":
   for part in ["request","result"]:
    name,_,frag=op[part+"_schema"].partition("#")
    canonical=ptr(load(b/name),frag)
    if json.loads(row[part+"_fields"])!=canonical:errors.append(f"UX mismatch {op['id']} {part}")
print(json.dumps({"counts":counts,"errors":errors},ensure_ascii=False,indent=2));sys.exit(bool(errors))
