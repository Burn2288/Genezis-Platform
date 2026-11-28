"""Pinned Git byte comparisons for document-only checker inputs."""
import hashlib,json,subprocess
from pathlib import Path

def verify(root,paths,source_sha,manifest_path=None):
    root=Path(root).resolve()
    manifest=json.loads(Path(manifest_path).read_text())if manifest_path else None
    pins={r['path']:r for r in manifest['files']}if manifest else {}
    inventory=[];failures=[]
    for path in sorted({Path(x).resolve()for x in paths}):
        relative=path.relative_to(root).as_posix();pin=pins.get(relative)
        if manifest and not pin:
            failures.append({'kind':'SOURCE_PIN_MISSING','path':relative});continue
        sha=pin['source_sha']if pin else source_sha
        git_path=pin['git_path']if pin else 'docs/d2/v2/'+relative
        result=subprocess.run(['git','show',sha+':'+git_path],capture_output=True)
        data=path.read_bytes();equal=result.returncode==0 and result.stdout==data
        inventory.append({'path':relative,'source_sha':sha,'git_path':git_path,'sha256':hashlib.sha256(data).hexdigest(),'source_blob_equal':equal})
        if not equal:failures.append({'kind':'SOURCE_BYTES_MISMATCH','path':relative,'source_sha':sha})
    return {'source_set':manifest['sources']if manifest else [source_sha],'inventory':inventory,'failures':failures,'method':'ACTUAL_GIT_SHOW_BYTE_EQUALITY'}
