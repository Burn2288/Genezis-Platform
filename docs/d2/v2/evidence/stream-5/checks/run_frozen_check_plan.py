"""Chief-authorized final document checks only; frozen inputs, in-process closure, output-only reporting."""
import sys
sys.dont_write_bytecode=True
import argparse,hashlib,json,runpy,tempfile
from pathlib import Path
from executed_dependency_closure import Trace


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--repo-root',type=Path,required=True);p.add_argument('--output-dir',type=Path,required=True);p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
    if not a.qualification_authorized:p.error('Final source X and chief authorization required; preparation does not authorize qualification')
    R=a.root.resolve();O=a.output_dir.resolve();O.mkdir(parents=True,exist_ok=True);C=R/'evidence/stream-5/checks';planpath=R/'evidence/stream-5/RESUME_01_FINAL_CHECK_PLAN.json';plan=json.loads(planpath.read_text())
    if (C/Path(__file__).name).read_bytes()!=Path(__file__).read_bytes():p.error('Executed runner differs from frozen source')
    trace=Trace();trace.start();results=[];environment=None
    with tempfile.TemporaryDirectory(prefix='s5-final-checks-')as tmp:
        context=dict(R=str(R),X=a.source_sha,O=str(O),T=tmp);old_argv=list(sys.argv);old_path=list(sys.path);sys.path.insert(0,str(C))
        try:
            for step in plan['steps']:
                if '/'in step['script']or not step['script'].endswith('.py'):raise ValueError('Only fixed documentary checker basename permitted')
                script=C/step['script'];argv=[str(script),*[x.format(**context)for x in step['args']]];sys.argv=argv;status=0;exception=None
                try:runpy.run_path(str(script),run_name='__main__')
                except SystemExit as error:status=int(error.code)if isinstance(error.code,int)else(0 if error.code is None else 1)
                except BaseException as error:status=1;exception=type(error).__name__
                results.append(dict(id=step['id'],exit_code=status,exception_class=exception,script_sha256=hashlib.sha256(script.read_bytes()).hexdigest(),report_group=step['report_group'],report_path=step['report'].format(**context)))
                if status!=step['expected_exit']or trace.uncaptured_children:break
            environment=trace.capture(R,a.repo_root)
        finally:sys.argv=old_argv;sys.path[:]=old_path
        # Reporting stage only: outcome comes from actual exits and capture completeness,
        # never from reading a previous report as a semantic oracle.
        success=len(results)==len(plan['steps'])and all(r['exit_code']==0 for r in results)and environment is not None and environment['capture_complete']
        relations={};git_inputs=None
        for result in results:
            file=Path(result['report_path'])
            if file.exists()and result['report_group']in ['relations','inputs']:
                value=json.loads(file.read_text())
                if result['report_group']=='relations':relations[result['id']]=value
                else:git_inputs=value
        auxiliary={}
        for name in ['realm-fields.csv','realm-cases.json','storage-fields.csv']:
            file=Path(tmp)/name
            if file.exists():auxiliary[name]=json.loads(file.read_text())if name.endswith('.json')else file.read_text()
        (O/'RESUME_01_FINAL_RELATIONS.json').write_text(json.dumps(dict(source_sha=a.source_sha,reporting_only=True,components=relations,auxiliary_output_evidence=auxiliary,runtime='NOT_RUN'),indent=2)+'\n')
        (O/'RESUME_01_FINAL_USED_INPUTS.json').write_text(json.dumps(dict(source_sha=a.source_sha,plan_sha256=hashlib.sha256(planpath.read_bytes()).hexdigest(),steps=results,git_inputs=git_inputs,executed_environment=environment,complete_documentary_execution=success,runtime='NOT_RUN',boundary='Actual same-process import/code/resource/binary closure; outputs are reporting only, not test oracles. Later dependency reuse and Y packaging require separate checks.'),indent=2)+'\n')
        status='S5_FINAL_DOCUMENTARY_READBACK_COMPLETE'if success else'S5_FINAL_DOCUMENTARY_READBACK_CHANGES_REQUIRED'
        (O/'RESUME_01_FINAL_QUALIFICATION.md').write_text('# S5 final source qualification\n\n'+status+'\n\nSource SHA: `'+a.source_sha+'`. Actual step statuses and dependencies: RESUME_01_FINAL_USED_INPUTS.json. Detailed shape/source checks: FINAL_SOURCE and companions; finite relations/storage/history: FINAL_RELATIONS; completeness probes: FINAL_OMISSIONS.\n\nAll420 achieved NONE; runtime/live/SQL/crypto/host/deploy/main NOT_RUN. No independent PASS/new percentage/overall READY assigned. Chief owns final single handoff and fresh delivery packaging/applicability.\n')
    print(json.dumps(dict(source_sha=a.source_sha,steps=len(results),expected_steps=len(plan['steps']),documentary_complete=success)))
    return not success

if __name__=='__main__':raise SystemExit(main())
