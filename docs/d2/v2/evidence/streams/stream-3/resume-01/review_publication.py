"""Bounded secret/PII added-text scan; does not print matching values."""
from pathlib import Path
import subprocess,re,json,hashlib,sys
base=sys.argv[1]if len(sys.argv)>1 else '7000614147ee37b1b3ea297880a5f8a4b232acf3'
paths=set(subprocess.check_output(['git','diff','--name-only',base],text=True).splitlines()+subprocess.check_output(['git','ls-files','--others','--exclude-standard'],text=True).splitlines());hits=[];payload=[]
patterns={'private_key':r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----','github_token':r'\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})\b','telegram_token':r'\b\d{7,12}:[A-Za-z0-9_-]{30,}\b','aws_key':r'\b(?:AKIA|ASIA)[A-Z0-9]{16}\b','email':r'\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b','phone':r'(?<![\w\d])\+\d[\d ()-]{8,}\d(?![\w\d])','credential_literal':r'''(?i)(?:password|api_key|access_token|refresh_token|client_secret)\s*[=:]\s*["'][A-Za-z0-9_./+\-=]{16,}["']'''}
for path in sorted(paths):
 p=Path(path)
 if not p.is_file()or p.name=='PUBLICATION_REVIEW.json':continue
 data=p.read_bytes();payload.append({'path':path,'sha256':hashlib.sha256(data).hexdigest()});old=subprocess.run(['git','show',base+':'+path],capture_output=True)
 if old.returncode:added=data.decode()
 else:
  diff=subprocess.check_output(['git','diff','--unified=0',base,'--',path],text=True);added='\n'.join(x[1:]for x in diff.splitlines()if x.startswith('+')and not x.startswith('+++'))
 for kind,pat in patterns.items():
  for m in re.finditer(pat,added):hits.append({'path':path,'kind':kind,'added_text_line':added[:m.start()].count('\n')+1})
result={'status':'BOUNDED_PAYLOAD_SECRET_PII_REVIEW','base_sha':base,'reviewed_payload':payload,'pattern_hits':hits,'limitations':'Synthetic/source documentary payload and added text reviewed; no claim of exhaustive sensitive-data detection or product execution.'}
Path('docs/d2/v2/evidence/streams/stream-3/resume-01/PUBLICATION_REVIEW.json').write_text(json.dumps(result,indent=2)+'\n');print({'payload_files':len(payload),'hits':hits});sys.exit(bool(hits))
