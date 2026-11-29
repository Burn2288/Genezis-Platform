"""Execute one documentary validator and capture its actual process closure as an output."""
import argparse,json,runpy,sys
from pathlib import Path
from executed_dependency_closure import Trace,verify_capture


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--capture-output',type=Path,required=True);p.add_argument('--document-root',type=Path,required=True);p.add_argument('--repo-root',type=Path,required=True);p.add_argument('--verify-capture',type=Path);p.add_argument('script',type=Path,nargs='?');p.add_argument('arguments',nargs=argparse.REMAINDER);a=p.parse_args()
    if a.verify_capture:
        result=verify_capture(json.loads(a.verify_capture.read_text())['executed_environment'],a.document_root,a.repo_root);a.capture_output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(dict(dependency_environment_unchanged=result['unchanged'],changes=len(result['changes']))));return not result['unchanged']
    if a.script is None:p.error('script required for actual invocation capture')
    if 'checks'not in a.script.parts and not a.script.name.startswith('check_'):p.error('Document validator script required')
    trace=Trace();trace.start();saved=list(sys.argv);old_path=list(sys.path);sys.path.insert(0,str(a.script.resolve().parent));sys.argv=[str(a.script),*a.arguments];status=0;exception_class=None
    try:runpy.run_path(str(a.script),run_name='__main__')
    except SystemExit as error:status=int(error.code) if isinstance(error.code,int)else(0 if error.code is None else 1)
    except BaseException as error:status=1;exception_class=type(error).__name__
    finally:
        # Capture before restoring script import search path; this is the actual validator process.
        environment=trace.capture(a.document_root,a.repo_root)
        if not environment['capture_complete']:status=1
        sys.argv=saved;sys.path[:]=old_path
        report=dict(document_source_sha=a.arguments[a.arguments.index('--source-sha')+1] if '--source-sha'in a.arguments else None,validator=a.script.name,validator_exit_code=status,validator_exception_class=exception_class,executed_environment=environment,runtime='NOT_RUN',boundary='Document validation only; environment closure is output evidence, not a consumed normative fixture or new source-SHA oracle.')
        a.capture_output.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(dict(validator_exit_code=status,actual_modules=len(environment['imported_modules']),dependency_files=len(environment['files']),distributions=[d['name']for d in environment['distributions']])));return status

if __name__=='__main__':raise SystemExit(main())
