"""Isolated argv metadata checks; executes no collector/product/native path."""
import ast,json
from pathlib import Path,PurePosixPath,PureWindowsPath
collector=Path(__file__).parents[1]/'qualification/dev08_collect.py'
tree=ast.parse(collector.read_text())
helper=next(n for n in tree.body if isinstance(n,ast.FunctionDef)and n.name=='validate_old_regression_argv')
namespace={'PurePosixPath':PurePosixPath,'OLD':Path('docs/development/DEV-07/qualification')}
exec(compile(ast.Module(body=[helper],type_ignores=[]),str(collector),'exec'),namespace)
check=namespace['validate_old_regression_argv']
valid=['/usr/bin/python3','/home/runner/work/project/source/docs/development/DEV-07/qualification/run.py','--repo','/home/runner/work/project/source','--binding','/tmp/control.json','--output','/tmp/working','--qualification-authorized']
local_windows_root=PureWindowsPath('C:/review/source')
assert str(local_windows_root)!=valid[3]
check(valid)
rejected=[]
variants={
 'wrong-program':{1:'/home/runner/work/project/source/other.py'},
 'missing-repo':{2:'--missing'},
 'duplicate-flag':{4:'--repo'},
 'root-traversal':{3:'/home/runner/work/project/source/../source'},
 'program-traversal':{1:'/home/runner/work/project/source/docs/development/DEV-07/qualification/../qualification/run.py'},
 'relative-root':{3:'source'},
 'alternate-root-program':{1:'/other/source/docs/development/DEV-07/qualification/run.py'},
 'empty-executable':{0:''},
}
for name,updates in variants.items():
 argv=valid.copy()
 for index,value in updates.items():argv[index]=value
 try:check(argv)
 except AssertionError:rejected.append(name)
 else:raise AssertionError('ACCEPTED:'+name)
try:check(valid+['--repo','/other'])
except AssertionError:rejected.append('extra-arguments')
else:raise AssertionError('ACCEPTED:extra-arguments')
# CLI normalization is a separate static assertion; no local source is loaded.
assert 'a.repo=a.repo.resolve()'in collector.read_text()
print(json.dumps({'scope':'isolated argv metadata only','valid_linux_record_with_different_simulated_windows_root':'accepted','rejected':rejected,'cli_repo_resolve':'present','product_native_full_ci_executed':False},indent=2))
