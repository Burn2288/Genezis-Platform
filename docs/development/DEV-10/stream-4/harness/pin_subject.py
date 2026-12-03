"""Pin a successful scoped Cargo test build BEFORE another compilation.
Run from the actual composed repo. Never infer a build from a different cwd.
"""
import hashlib,json,pathlib,re,shutil,subprocess,sys
build=pathlib.Path(sys.argv[1]); out=pathlib.Path(sys.argv[2])
record=json.loads((build/'record.json').read_text())
assert record['exit']==0 and record['command'][1]=='test' and '--lib' in record['command']
assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==record['source'],'wrong build workspace/revision'
assert subprocess.check_output(['git','rev-parse','HEAD^{tree}'],text=True).strip()==record['tree']
assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip(),'tracked source changed after build'
for name,digest in record['inputs'].items(): assert hashlib.sha256(pathlib.Path(name).read_bytes()).hexdigest()==digest,name
stderr=(build/'stderr.txt').read_text()
paths=re.findall(r'(?:Running unittests|Executable unittests)[^\n]*\(([^\n)]+)\)',stderr)
assert len(set(paths))==1,'exact compiler test artifact absent/ambiguous'
binary=pathlib.Path(paths[0]); assert binary.is_file()
schema=pathlib.Path('docs/development/DEV-10/migrations/001_isolated_identity_session.sql')
out.mkdir(parents=True,exist_ok=False)
shutil.copyfile(binary,out/'probe');(out/'probe').chmod(0o555)
shutil.copyfile(schema,out/'schema.sql');(out/'schema.sql').chmod(0o444)
record.update({'binary_path':str((out/'probe').resolve()),'binary_sha256':hashlib.sha256((out/'probe').read_bytes()).hexdigest(),'schema_path':str((out/'schema.sql').resolve()),'schema_sha256':hashlib.sha256((out/'schema.sql').read_bytes()).hexdigest(),'check_ref':'check/dev-10-s4-composed'})
(out/'subject.json').write_text(json.dumps(record,indent=2)+'\n');(out/'subject.json').chmod(0o444)
print(str((out/'subject.json').resolve()))
