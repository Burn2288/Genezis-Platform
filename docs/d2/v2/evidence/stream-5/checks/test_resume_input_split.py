"""Synthetic Git controls for exact input/output applicability classification only."""
import copy
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

C='docs/d2/v2/evidence/stream-5/checks/check_resume_input_set.py'
S='docs/d2/v2/evidence/stream-5/RESUME_01_INPUT_SELECTION.json'
N='docs/d2/v2/08_CONTRACTS.md'
O='docs/d2/v2/evidence/chief/RESUME_01_FINAL_APPLICABILITY.json'
ORACLE='docs/d2/v2/evidence/chief/CONSUMED_ORACLE.json'

def main():
    source=Path(__file__).with_name('check_resume_input_set.py')
    spec=importlib.util.spec_from_file_location('split',source);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
    destination=Path(sys.argv[1]);cases=[]
    with tempfile.TemporaryDirectory(prefix='s5-input-split-') as tmp:
        root=Path(tmp)
        def git(*a):return subprocess.check_output(['git',*a],cwd=root,stderr=subprocess.PIPE).decode().strip()
        def write(path,data):
            p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(data)
        def commit():
            git('add','.');git('-c','user.name=Document Fixture','-c','user.email=fixture@example.invalid','commit','-qm','Synthetic document control');return git('rev-parse','HEAD')
        git('init','-q');git('config','core.autocrlf','false');write(C,source.read_text());write(N,'accepted norm\n');write(ORACLE,'{"expected":1}\n')
        row=dict(path=O,classification='UNCONSUMED_REPORT_OUTPUT',reason='Unconsumed final output',owner='Chief',delivery_check='Rerun delivery packaging on Y',scope='Semantic output only')
        selection=dict(paths=[C,S,N,ORACLE],directories=['docs/d2/v2/evidence/chief','docs/d2/v2/schemas'],globs=['docs/d2/v2/*.json'],non_consumed_outputs=[row,dict(row,path='docs/d2/v2/MANIFEST.json',classification='DELIVERY_PACKAGING_METADATA')])
        write(S,json.dumps(selection));base=commit()
        original_cwd=Path.cwd();os.chdir(root)
        try:
            frozen=m.inventory(base,selection)
            changes=[('declared-output-add',O,'{"result":1}\n',True),('packaging-update','docs/d2/v2/MANIFEST.json','{"delivery":"Y"}\n',True),('consumed-norm-change',N,'changed norm\n',False),('consumed-oracle-change',ORACLE,'{"expected":2}\n',False),('consumed-helper-change',C,source.read_text()+'\n# changed\n',False),('schema-discovery-add','docs/d2/v2/schemas/new.schema.json','{}\n',False),('unlisted-report-add','docs/d2/v2/evidence/chief/UNLISTED.json','{}\n',False),('selection-change',S,json.dumps(dict(selection,rules=['changed'])),False)]
            for index,(name,path,data,expected) in enumerate(changes):
                git('switch','-q','-C','case'+str(index),base);write(path,data);delivery=commit();delta=m.compare(frozen,m.inventory(delivery,selection));assert delta['semantic_inputs_unchanged']==expected,(name,delta)
                cases.append(dict(id=name,expected_semantic_inputs_unchanged=expected,observed=delta['semantic_inputs_unchanged'],changed_inputs=delta['changed_inputs'],changed_discovery=delta['changed_discovery'],changed_outputs=delta['changed_non_consumed_outputs']))
            for name,output in [('consumed-report-exclusion',dict(row,path=ORACLE)),('script-exclusion',dict(row,path=C)),('schema-exclusion',dict(row,path='docs/d2/v2/schemas/new.schema.json')),('wildcard-exclusion',dict(row,path='docs/d2/v2/evidence/chief/*.json'))]:
                bad=copy.deepcopy(selection);bad['non_consumed_outputs'].append(output)
                try:m.output_classification(bad)
                except ValueError:cases.append(dict(id=name,rejected=True))
                else:raise AssertionError(name)
            # Existing declared outputs may change/disappear without changing semantic input membership.
            git('switch','-q','-C','output-existing',base);write(O,'{"old":1}\n');output_source=commit()
            for name,delete in [('declared-output-modify',False),('declared-output-delete',True)]:
                git('switch','-q','-C',name,output_source)
                if delete:(root/O).unlink()
                else:write(O,'{"new":2}\n')
                delivery=commit();delta=m.compare(m.inventory(output_source,selection),m.inventory(delivery,selection));assert delta['semantic_inputs_unchanged'] and O in delta['changed_non_consumed_outputs']
                cases.append(dict(id=name,semantic_inputs_unchanged=True,changed_outputs=delta['changed_non_consumed_outputs']))
            git('switch','-q','-C','combined',base);write(O,'{}\n');write(N,'changed norm\n');delivery=commit();delta=m.compare(frozen,m.inventory(delivery,selection));assert not delta['semantic_inputs_unchanged'] and N in delta['changed_inputs']
            cases.append(dict(id='output-does-not-hide-consumed-change',rejected=True))
            # Real CLI confirms pin/exit behavior, not only compare() output.
            git('switch','-q','-C','cli',base);write(O,'{}\n');delivery=commit()
            command=[sys.executable,str(root/C),'--source-sha',base,'--delivery-sha',delivery,'--selection',str(root/S),'--output',str(root/'result.json')]
            result=subprocess.run(command,cwd=root,capture_output=True,text=True);assert result.returncode==0,result.stderr
            observed=json.loads((root/'result.json').read_text());assert observed['applicable_unchanged_selected_inputs'] and observed['selection_in_source'] and observed['execution_checker_in_source_selection']
            cases.append(dict(id='cli-source-pins-report-only',exit_code=result.returncode,semantic_applicable=True,packaging_check='MUST_RERUN_ON_Y'))
            fake=copy.deepcopy(selection);fake['rules']=['unfrozen selection change'];fake_path=root/'unfrozen-selection.json';fake_path.write_text(json.dumps(fake))
            bad_command=command.copy();bad_command[bad_command.index('--selection')+1]=str(fake_path)
            result=subprocess.run(bad_command,cwd=root,capture_output=True,text=True);assert result.returncode==1,result.stderr
            observed=json.loads((root/'result.json').read_text());assert not observed['selection_in_source'] and not observed['applicable_unchanged_selected_inputs']
            cases.append(dict(id='cli-unfrozen-selection-rejected',exit_code=1,semantic_applicable=False))
        finally:os.chdir(original_cwd)
    import hashlib
    destination.write_text(json.dumps(dict(status='SYNTHETIC_DOCUMENT_APPLICABILITY_CONTROLS_ONLY',cases=cases,all_matched=True,checker_sha256=hashlib.sha256(source.read_bytes()).hexdigest(),control_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED'),indent=2)+'\n')
    print(json.dumps(dict(controls=len(cases),all_matched=True)))

if __name__=='__main__':main()
