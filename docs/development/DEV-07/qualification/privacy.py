"""Fail closed before persistence/hash. Private values exist only in run memory."""
import base64,json,re,urllib.parse
from pathlib import Path
class PrivateOutputBlocked(Exception):
 def __str__(self):return 'PRIVATE_OUTPUT_BLOCKED'
class Guard:
 def __init__(self):self.patterns={b'DEV07_PRIVATE_'}
 def register(self,value):
  if isinstance(value,str):value=value.encode()
  if not value:return
  self.patterns.update([value,urllib.parse.quote_from_bytes(value,safe='').encode(),json.dumps(value.decode(errors='replace'))[1:-1].encode(),base64.b64encode(value),base64.urlsafe_b64encode(value)])
 def inspect(self,data):
  if any(p in data for p in self.patterns if p)or re.search(rb'-----BEGIN (?:RSA |EC |OPENSSH |ENCRYPTED )?PRIVATE KEY-----|postgres(?:ql)?://',data):raise PrivateOutputBlocked()
 def persist(self,path,data):
  self.inspect(data);path=Path(path);path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data)
