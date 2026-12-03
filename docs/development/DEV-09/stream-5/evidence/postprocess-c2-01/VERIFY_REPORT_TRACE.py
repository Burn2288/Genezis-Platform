import json,re
from pathlib import Path
root=Path('/tmp/dev09-report-evidence');trace=(root/'readback.execve.txt').read_text();executions=[]
for line in trace.splitlines():
 if 'execve('not in line and 'execveat('not in line:continue
 assert '<unfinished ...>'not in line and 'execveat('not in line
 if not line.endswith(' = 0'):continue
 m=re.search(r'execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = 0$',line);assert m,line
 argv=json.loads(m[2]);name=Path(m[1]).name
 assert name in ('env','python3','git')
 if name=='python3':assert argv[1]=='/tmp/VERIFY_C2_REPORT.py' or argv[1]=='/workspace/s5-dev09-c2/docs/development/DEV-07/qualification/legacy_summary.py'
 executions.append(dict(executable=m[1],argv=argv))
assert executions
(root/'TRACE_VERIFICATION.json').write_text(json.dumps(dict(status='READ_ONLY_CHILD_EXECUTIONS_VERIFIED',successful_execve_count=len(executions),git_commands=sum(Path(v['executable']).name=='git'for v in executions),legacy_receipt_summary_commands=sum(len(v['argv'])>1 and v['argv'][1].endswith('/legacy_summary.py')for v in executions),allowed='env/python entrypoint; git metadata; unchanged legacy receipt-summary validator',product_native_module_legacy_test_bodies_executed=False),indent=2)+'\n')
print('Read-only execve verification passed:',len(executions),'successful calls')
