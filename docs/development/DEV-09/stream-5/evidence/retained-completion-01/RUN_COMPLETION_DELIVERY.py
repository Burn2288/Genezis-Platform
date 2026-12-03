import sys;sys.dont_write_bytecode=True
import json,os,subprocess,time
from pathlib import Path
repo=Path('/workspace/s5-dev09-completion');root=Path('/tmp/dev09-completion-delivery');execution=Path('/workspace/s5-dev09-c2')
source=subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD']).decode().strip();tree=subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD^{tree}']).decode().strip()
program=repo/'docs/development/DEV-09/qualification/dev09_completion.py'
common=['--execution-repo',str(execution),'--candidate-repo',str(repo),'--verifier-repo',str(repo),'--execution-binding','/tmp/dev09-c2-official-binding.json','--control',str(root/'control-proposed.json'),'--archive','/workspace/attachments/cb808bb6-731c-4e50-ae91-9c583e65dfea/c2-partial.zip','--local-review']
commands=[]
for mode,extra in [('complete',['--output',str(root/'core')]),('seal',['--input',str(root/'core'),'--trace',str(root/'complete.execve.txt'),'--output',str(root/'published')]),('collect',['--input',str(root/'published')])]:
 argv=['strace','-f','-qq','-s','65535','-e','trace=execve,execveat','-o',str(root/(mode+'.execve.txt')),sys.executable,str(program),mode,*common,*extra]
 started=time.monotonic();p=subprocess.run(argv,cwd=repo,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'),capture_output=True)
 (root/(mode+'.stdout.txt')).write_bytes(p.stdout);(root/(mode+'.stderr.txt')).write_bytes(p.stderr)
 commands.append(dict(mode=mode,argv=argv,actual_exit=p.returncode,duration_seconds=time.monotonic()-started,verifier_source=source,verifier_tree=tree,execution_source='184a89c53557f676407c2e6328dbc9571a63876e',product_test_bodies_executed=False))
 (root/'COMMANDS.json').write_text(json.dumps(commands,indent=2)+'\n')
 print(mode,p.returncode,flush=True)
 assert p.returncode==0
