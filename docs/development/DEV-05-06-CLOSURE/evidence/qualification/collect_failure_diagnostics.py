"""Separate failure-only diagnostics. Never qualification evidence or a PASS gate.

Copy only RESULT.json and named stdout/stderr text logs at fixed X6 runner-chain
locations. Never recurse into source, target, checker, binaries or material.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys

X6='ec2534650b3b61b9c6fa7c281153ac7987bee980'
TREE='c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
LOG=re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,127}\.(?:stdout|stderr)\.txt\Z')
MAX_FILE=32*1024*1024
MAX_TOTAL=128*1024*1024
STAGES=[Path('.')]+[Path('legacy').joinpath(*(['regression']*depth)) for depth in range(8)]


def directory_fd(path):
    path=Path(os.path.abspath(path))
    fd=os.open('/',os.O_RDONLY|os.O_DIRECTORY)
    try:
        for part in path.parts[1:]:
            child=os.open(part,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,dir_fd=fd)
            os.close(fd);fd=child
        return fd
    except BaseException:
        os.close(fd);raise


def descend(root,parts):
    fd=os.dup(root)
    try:
        for part in parts:
            child=os.open(part,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,dir_fd=fd)
            os.close(fd);fd=child
        return fd
    except BaseException:
        os.close(fd);raise


def read_file(parent,name):
    fd=os.open(name,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=parent)
    try:
        before=os.fstat(fd)
        if not stat.S_ISREG(before.st_mode) or before.st_size>MAX_FILE:
            raise ValueError('Not a bounded regular diagnostic file')
        data=bytearray()
        while len(data)<=MAX_FILE:
            chunk=os.read(fd,min(65536,MAX_FILE+1-len(data)))
            if not chunk:break
            data.extend(chunk)
        after=os.fstat(fd)
        identity=lambda s:(s.st_dev,s.st_ino,s.st_mode,s.st_size,s.st_mtime_ns,s.st_ctime_ns)
        if len(data)>MAX_FILE or len(data)!=before.st_size or identity(before)!=identity(after):
            raise ValueError('Diagnostic file changed or exceeded bound')
        if b'\0' in data or data.startswith(b'\x7fELF'):
            raise ValueError('Binary diagnostic denied')
        data.decode('utf-8-sig')
        return bytes(data)
    finally:os.close(fd)


def collect(output,stage,privacy,patterns,outcome='failure'):
    assert outcome in ('failure','cancelled','skipped','unknown')
    output=Path(os.path.abspath(output));stage=Path(os.path.abspath(stage))
    assert stage!=output and output not in stage.parents and stage not in output.parents
    assert not stage.exists() and not stage.is_symlink(),'fresh separate diagnostic stage required'
    manifest={'status':'DIAGNOSTICS_ONLY_FOR_UNSUCCESSFUL_ATTEMPT','qualification_status':'NOT_QUALIFIED',
        'replay_outcome':outcome,'changes_to_normal_completeness_gates':False,'source':X6,'source_tree':TREE,
        'chain_max_regression_depth':7,'copied':[],'blocked':[],'absent_stages':[],'bytes_copied':0}
    parent=directory_fd(stage.parent)
    os.close(parent)
    stage.mkdir()
    root=None
    def persist(parent,name,relative):
        label=relative.as_posix()
        try:
            try:privacy.inspect(label.encode(),patterns)
            except Exception:
                label='BLOCKED_DIAGNOSTIC_PATH';raise
            data=read_file(parent,name)
            # Mandatory guard BEFORE any destination write or artifact hash.
            privacy.inspect(data,patterns)
            if manifest['bytes_copied']+len(data)>MAX_TOTAL:
                raise ValueError('Total diagnostic bound exceeded')
            privacy.persist_checked(stage/'diagnostics'/relative,data,patterns)
            manifest['copied'].append({'path':relative.as_posix(),'bytes':len(data),
                'sha256':hashlib.sha256(data).hexdigest()})
            manifest['bytes_copied']+=len(data)
        except Exception as error:
            manifest['blocked'].append({'path':label,'failure_class':type(error).__name__})
    try:
        root=directory_fd(output)
        for relative in STAGES:
            parts=relative.parts
            try:current=descend(root,parts)
            except FileNotFoundError:
                manifest['absent_stages'].append(relative.as_posix());continue
            except OSError as error:
                manifest['blocked'].append({'path':relative.as_posix(),'failure_class':type(error).__name__});continue
            try:
                try:os.stat('RESULT.json',dir_fd=current,follow_symlinks=False)
                except FileNotFoundError:pass
                else:persist(current,'RESULT.json',relative/'RESULT.json')
                try:logs=os.open('logs',os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,dir_fd=current)
                except FileNotFoundError:continue
                except OSError as error:
                    manifest['blocked'].append({'path':(relative/'logs').as_posix(),'failure_class':type(error).__name__});continue
                try:
                    names=sorted(name for name in os.listdir(logs) if LOG.fullmatch(name))
                    if len(names)>256:
                        manifest['blocked'].append({'path':(relative/'logs').as_posix(),'failure_class':'TooManyLogs'})
                    for name in names[:256]:persist(logs,name,relative/'logs'/name)
                finally:os.close(logs)
            finally:os.close(current)
    except OSError as error:
        manifest['blocked'].append({'path':'.','failure_class':type(error).__name__})
    finally:
        if root is not None:os.close(root)
    if not manifest['copied']:manifest['status']='FAILURE_DIAGNOSTICS_UNAVAILABLE'
    elif manifest['blocked']:manifest['status']='PARTIAL_FAILURE_DIAGNOSTICS_ONLY'
    encoded=(json.dumps(manifest,indent=2)+'\n').encode()
    privacy.persist_checked(stage/'DIAGNOSTIC_MANIFEST.json',encoded,patterns)
    return manifest


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ('repo','output','stage'):parser.add_argument('--'+key,type=Path,required=True)
    parser.add_argument('--replay-outcome',choices=('failure','cancelled','skipped','unknown'),required=True)
    args=parser.parse_args();repo=args.repo.resolve()
    def git(*cmd):return subprocess.check_output(['git','-C',str(repo),*cmd])
    assert git('rev-parse','HEAD').decode().strip()==X6
    assert git('rev-parse','HEAD^{tree}').decode().strip()==TREE
    paths=['docs/development/DEV-06/evidence/privacy.py','docs/development/DEV-06/fixtures/secret_cases.json']
    for path in paths:assert (repo/path).read_bytes()==git('show',X6+':'+path)
    spec=importlib.util.spec_from_file_location('x6_diagnostic_privacy',repo/paths[0]);privacy=importlib.util.module_from_spec(spec);spec.loader.exec_module(privacy)
    patterns=privacy.fixture_patterns(repo/paths[1])
    result=collect(args.output,args.stage,privacy,patterns,args.replay_outcome)
    print(json.dumps({'status':result['status'],'copied':len(result['copied']),'blocked':len(result['blocked']),
                      'qualification_status':'NOT_QUALIFIED'}))
    return bool(result['blocked'] or not result['copied'])


if __name__=='__main__':raise SystemExit(main())
