"""Chief external reporting roles. Never substitutes for exact-source guards."""
import json,re
from pathlib import Path
def roles():
 d=json.loads(Path('.DEV09_CURRENT_ROLES.json').read_bytes())
 assert all(re.fullmatch('[0-9a-f]{40}',d[k])for k in ['source','tree'])
 assert re.fullmatch(r'dev/dev-09-source-c[2-9][0-9]*',d['source_ref'])
 assert re.fullmatch(r'auditor/dev09-approved-qualification-c[2-9][0-9]*',d['control_ref'])
 assert re.fullmatch(r'\.ci9-c[2-9][0-9]*',d['artifact_root'])
 return d
