"""Real FormatChecker import/byte/resource closure controls; synthetic mutations only in temp workspace."""
import copy,importlib,importlib.util,json,sys,tempfile,subprocess
from pathlib import Path
from executed_dependency_closure import Trace,verify_capture,sha


def main():
    output=Path(sys.argv[1]);repo=Path(sys.argv[2]);checks=[]
    with tempfile.TemporaryDirectory(prefix='s5-closure-')as folder:
        root=Path(folder);package=root/'closure_fixture';package.mkdir();code=package/'__init__.py';data=package/'resource.json';code.write_text('VALUE=1\n');data.write_text('{"value":1}\n');sys.path.insert(0,str(root))
        trace=Trace();trace.start()
        from jsonschema import Draft202012Validator,FormatChecker
        checker=FormatChecker();assert Draft202012Validator({'type':'string','format':'idn-hostname'},format_checker=checker).is_valid('bücher.example')
        imported=importlib.import_module('closure_fixture');assert imported.VALUE==1
        captured=trace.capture(root,repo)
        def check(name,condition):assert condition,name;checks.append(dict(id=name,matched=True))
        check('actual-idna-import',any(r['module']=='idna'for r in captured['imported_modules']))
        idna=next(d for d in captured['distributions']if d['name'].lower()=='idna');check('idna-distribution-files-byte-hashed',bool(idna['recorded_files'])and all(any(r['path']==p and r['sha256']for r in captured['files'])for p in idna['recorded_files']))
        check('actual-stdlib-json-file',any('json/decoder.py'in r['path']for r in captured['files']))
        check('actual-native-module-file',any(r['path'].endswith(('.so','.pyd'))for r in captured['files']))
        check('unchanged-closure',verify_capture(captured,root,repo)['unchanged'])
        before=data.read_text();data.write_text('{"value":2}\n');check('changed-resource-rejected',not verify_capture(captured,root,repo)['unchanged']);data.write_text(before)
        extra=package/'unlisted.json';extra.write_text('{}\n');check('new-package-resource-rejected',any(r['kind']=='PACKAGE_RESOURCE_MEMBERSHIP_CHANGED'for r in verify_capture(captured,root,repo)['changes']));extra.unlink()
        before=code.read_text();code.write_text('VALUE=2\n');check('changed-imported-helper-rejected',not verify_capture(captured,root,repo)['unchanged']);code.write_text(before)
        expected=copy.deepcopy(captured);idna_path=idna['recorded_files'][0];next(r for r in expected['files']if r['path']==idna_path)['sha256']='0'*64;check('idna-expected-byte-mismatch-rejected',any(r.get('path')==idna_path for r in verify_capture(expected,root,repo)['changes']))
        expected=copy.deepcopy(captured);expected['installed_distribution_census'].append(['synthetic_optional_package','1']);check('optional-availability-change-rejected',not verify_capture(expected,root,repo)['unchanged'])
        top=root/'new_optional.py';top.write_text('VALUE=1\n');check('new-search-candidate-rejected',any(r['kind']=='IMPORT_SEARCH_MEMBERSHIP_CHANGED'for r in verify_capture(captured,root,repo)['changes']));top.unlink()
        check('restored-closure-valid',verify_capture(captured,root,repo)['unchanged'])
        child_trace=Trace();child_trace.start();subprocess.run([sys.executable,'-c','pass'],check=True)
        child=child_trace.capture(root,repo);check('uncaptured-child-rejected',not child['capture_complete']and not verify_capture(child,root,repo)['unchanged'])
        import jsonschema._format
        format_sha=sha(Path(jsonschema._format.__file__))
        sys.path.remove(str(root));sys.modules.pop('closure_fixture',None)
    output.write_text(json.dumps(dict(status='EXECUTED_DOCUMENT_VALIDATOR_DEPENDENCY_CONTROLS_ONLY',checks=checks,idna_version=idna['version'],idna_recorded_files=len(idna['recorded_files']),jsonschema_format_sha256=format_sha,actual_imported_modules=len(captured['imported_modules']),actual_dependency_files=len(captured['files']),runtime='NOT_RUN',scope='No installed package modified: actual temp package/resource mutations, plus simulated expected-idna-hash/census mismatches. No product/network/SQL/provider/crypto execution.'),indent=2)+'\n');print(json.dumps(dict(controls=len(checks),all_matched=True,idna_version=idna['version'])))

if __name__=='__main__':main()
