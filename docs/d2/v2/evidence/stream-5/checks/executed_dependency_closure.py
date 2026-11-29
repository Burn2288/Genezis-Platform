"""Capture actual validator-process imports/code/binaries/resources; no environment values or product IO."""
import hashlib
import importlib.metadata as metadata
import os
import shutil
from pathlib import Path
import sys
import sysconfig


def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()


def runtime_roots(document_root=None,repo_root=None):
    roots={'python_prefix':Path(sys.base_prefix).resolve(),'stdlib':Path(sysconfig.get_path('stdlib')).resolve()}
    if repo_root:roots['repo']=Path(repo_root).resolve()
    if document_root:roots['source']=Path(document_root).resolve()
    return roots


def locator(path,roots):
    path=Path(path).resolve()
    for name,root in sorted(roots.items(),key=lambda x:len(str(x[1])),reverse=True):
        if path==root:return name+':'
        if root in path.parents:return name+':'+path.relative_to(root).as_posix()
    raise ValueError('Executed dependency outside classified roots; add precise nonsecret root mapping before capture')


def resolve(key,roots):
    name,relative=key.split(':',1)
    if name not in roots or '..'in Path(relative).parts:raise ValueError('Invalid dependency locator')
    return roots[name]/relative


def census():return sorted((d.metadata['Name'],d.version)for d in metadata.distributions())


def search_membership(roots):
    result={}
    for raw in sys.path:
        path=Path(raw or os.getcwd()).resolve()
        # Root identities are hashed when outside published source/Python roots; no PYTHONPATH values exposed.
        try:key=locator(path,roots)
        except ValueError:key='opaque_search_root:'+hashlib.sha256(str(path).encode()).hexdigest()
        if path.is_file():result[key]={'file_sha256':sha(path)}
        elif path.is_dir():
            names=sorted(p.name for p in path.iterdir()if p.is_dir()and p.name.isidentifier() or p.is_file()and p.suffix in ['.py','.pyc','.so','.pyd','.zip'])
            result[key]={'candidate_membership_sha256':hashlib.sha256('\0'.join(names).encode()).hexdigest()}
        else:result[key]={'absent':True}
    return result


class Trace:
    def __init__(self):
        self.executed=set();self.import_attempts=set();self.tools={};self.uncaptured_children=set();self.active=False
    def audit(self,event,args):
        if not self.active:return
        if event=='exec' and args and hasattr(args[0],'co_filename'):
            path=Path(args[0].co_filename)
            if path.is_file():self.executed.add(path.resolve())
        elif event=='import' and args:
            self.import_attempts.add(args[0])
            if len(args)>1 and isinstance(args[1],str)and Path(args[1]).is_file():self.executed.add(Path(args[1]).resolve())
        elif event=='subprocess.Popen' and args:
            executable=args[0]
            if isinstance(executable,(str,bytes)):
                resolved=shutil.which(os.fsdecode(executable))
                if resolved:
                    name=Path(resolved).name
                    self.tools[name]=Path(resolved).resolve()
                    if name!='git':self.uncaptured_children.add(name)
    def start(self):sys.addaudithook(self.audit);self.active=True
    def capture(self,document_root=None,repo_root=None):
        self.active=False;roots=runtime_roots(document_root,repo_root);files=set(self.executed);packages=set();modules=[];resource_roots=set()
        for name,module in list(sys.modules.items()):
            if module is None:continue
            spec=getattr(module,'__spec__',None);origin=getattr(spec,'origin',None)
            row={'module':name,'origin_kind':'BUILTIN_OR_FROZEN'if origin in ['built-in','frozen']else'FILE_OR_NAMESPACE'}
            for attribute in ['__file__','__cached__']:
                value=getattr(module,attribute,None)
                if value and Path(value).is_file():files.add(Path(value).resolve());row[attribute]=locator(value,roots)
            for value in getattr(module,'__path__',[])or[]:
                path=Path(value)
                if path.is_dir():resource_roots.add(path.resolve())
            modules.append(row)
        mapping=metadata.packages_distributions()
        for name in set(sys.modules)|self.import_attempts:
            packages.update(mapping.get(name.split('.')[0],[]))
        distributions=[]
        for name in sorted(packages):
            dist=metadata.distribution(name);listed=[]
            for item in dist.files or []:
                path=dist.locate_file(item)
                if path.is_file():files.add(path.resolve());listed.append(locator(path,roots))
            distributions.append(dict(name=name,version=dist.version,recorded_files=sorted(listed)))
        memberships={}
        # Whole imported package trees include resources and unlisted new files, not a fixed seven-package approximation.
        for root in sorted(resource_roots):
            members=[]
            for path in root.rglob('*'):
                if path.is_file():files.add(path.resolve());members.append(locator(path,roots))
            memberships[locator(root,roots)]=sorted(members)
        executable=Path(sys.executable).resolve();files.add(executable)
        library=Path(sysconfig.get_config_var('LIBDIR')or'')/str(sysconfig.get_config_var('LDLIBRARY')or'')
        if library.is_file():files.add(library.resolve())
        file_rows=[dict(path=locator(p,roots),bytes=p.stat().st_size,sha256=sha(p))for p in sorted(files)]
        return dict(kind='ACTUAL_SAME_PROCESS_VALIDATOR_DEPENDENCY_CLOSURE', capture_complete=not self.uncaptured_children, uncaptured_child_processes=sorted(self.uncaptured_children), tool_executables=[dict(name=n,sha256=sha(p))for n,p in sorted(self.tools.items())],python=sys.version,executable=locator(executable,roots),files=sorted(file_rows,key=lambda x:x['path']),distributions=distributions,package_memberships=memberships,imported_modules=sorted(modules,key=lambda x:x['module']),attempted_imports=sorted(self.import_attempts),installed_distribution_census=census(),search_membership=search_membership(roots),scope='Actual imports and executed code filenames in this validator invocation, including wrapper overhead; entire owning distributions/imported package resource trees and actual cached/native files. Builtin/frozen modules covered by Python executable/runtime library. No OS/kernel/deployment equivalence claimed. No environment variable values captured.')


def verify_capture(before,document_root=None,repo_root=None):
    roots=runtime_roots(document_root,repo_root);changes=[]
    if not before.get('capture_complete',False):changes.append(dict(kind='UNCAPTURED_CHILD_PROCESS_DEPENDENCIES'))
    for row in before.get('tool_executables',[]):
        resolved=shutil.which(row['name'])
        if not resolved or sha(Path(resolved))!=row['sha256']:changes.append(dict(kind='EXECUTED_TOOL_BYTES_CHANGED',tool=row['name']))
    for row in before['files']:
        path=resolve(row['path'],roots)
        if not path.is_file()or sha(path)!=row['sha256']:changes.append(dict(kind='DEPENDENCY_BYTES_CHANGED',path=row['path']))
    for key,expected in before['package_memberships'].items():
        root=resolve(key,roots);actual=sorted(locator(p,roots)for p in root.rglob('*')if p.is_file())if root.is_dir()else[]
        if actual!=expected:changes.append(dict(kind='PACKAGE_RESOURCE_MEMBERSHIP_CHANGED',path=key))
    if before['installed_distribution_census']!=[list(v)for v in census()] and before['installed_distribution_census']!=census():changes.append(dict(kind='OPTIONAL_PACKAGE_AVAILABILITY_OR_VERSION_CHANGED'))
    if before['search_membership']!=search_membership(roots):changes.append(dict(kind='IMPORT_SEARCH_MEMBERSHIP_CHANGED'))
    if before['python']!=sys.version:changes.append(dict(kind='PYTHON_VERSION_CHANGED'))
    return dict(unchanged=not changes,changes=changes,scope='Dependency-byte applicability only, not semantic outcome/packaging acceptance. Original closure is qualification output, not a semantic oracle.')
