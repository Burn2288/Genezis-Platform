"""Root external Windows audit guard; does not replace any source validator.

CPython Windows emits subprocess.Popen args as a command-line string. Normalize
that native ABI with CommandLineToArgvW, then enforce the same finite child policy.
The immutable Linux source hook remains used unchanged in the controlled CI.
"""
import ctypes,sys,os
from pathlib import Path
def install(execution):
    assert os.name=='nt'
    shell=ctypes.WinDLL('shell32',use_last_error=True)
    split=shell.CommandLineToArgvW
    split.argtypes=[ctypes.c_wchar_p,ctypes.POINTER(ctypes.c_int)]
    split.restype=ctypes.POINTER(ctypes.c_wchar_p)
    free=ctypes.WinDLL('kernel32',use_last_error=True).LocalFree
    free.argtypes=[ctypes.c_void_p];free.restype=ctypes.c_void_p
    counts={'git_metadata':0,'legacy_receipt_summary':0}
    def audit(event,args):
        if event in ('os.system','os.exec','os.posix_spawn'):raise AssertionError('NON_READONLY_EXECUTION')
        if event!='subprocess.Popen':return
        executable,argv,cwd,env=args
        if isinstance(argv,str):
            count=ctypes.c_int();ptr=split(argv,ctypes.byref(count));assert ptr
            try:argv=[ptr[i]for i in range(count.value)]
            finally:free(ctypes.cast(ptr,ctypes.c_void_p))
        assert type(argv)is list and argv
        name=Path(executable or argv[0]).name.lower()
        if name in ('git','git.exe'):
            words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0]
            assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
            counts['git_metadata']+=1
        else:
            assert name in ('python3','python3.exe','python','python.exe')and len(argv)==6
            assert argv[:4]==['python3',str(execution/'docs/development/DEV-07/qualification/legacy_summary.py'),'--repo',str(execution)]and argv[4]=='--receipt'
            counts['legacy_receipt_summary']+=1
    sys.addaudithook(audit)
    return counts
