"""Finite Core CLI parse/order checks; no DB or network fixture required."""
import argparse,hashlib,json,os,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();assert not a.output.exists();a.output.mkdir(parents=True)
root=Path(__file__).resolve().parents[4];result={'source':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root).decode().strip(),'tree':subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=root).decode().strip(),'binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),'cases':[]}
with tempfile.TemporaryDirectory(prefix='s4-dev07-cli-') as temporary:
 directory=Path(temporary);bad=directory/'bad.json';bad.write_bytes(b'not-json-synthetic')
 config=directory/'config.json';value=json.loads((root/'docs/development/DEV-06/fixtures/synthetic.json').read_text());value['process_mode']='all';config.write_text(json.dumps(value))
 def serve(path,mode='all'):return ['serve','--mode',mode,'--config',str(path),'--release','/synthetic/release.json','--release-authorization','synthetic-auth','--release-trust','/synthetic/trust']
 cases=[('help',['--help'],0,'serve'),('version',['--version'],0,'genezis-core'),('legacy_bare_serve',['serve'],64,'unsupported arguments'),('invalid_config_first',serve(bad),78,'CONFIG_INVALID'),('mode_mismatch_first',serve(config,'worker'),78,'CONFIG_INVALID'),('duplicate_mode',serve(config)+['--mode','all'],64,'unsupported arguments'),('relative_config',serve(Path('relative-config')),64,'unsupported arguments'),('missing_config',serve(directory/'missing.json'),78,'CONFIG_INVALID'),('no_argument_echo',['S4_CLI_ECHO_CANARY'],64,'unsupported arguments')]
 environment=dict(os.environ,DATABASE_URL='S4_INVALID_ENV_DATABASE',GENEZIS_CONFIG='S4_INVALID_ENV_CONFIG')
 for name,args,expected,marker in cases:
  r=subprocess.run([str(a.binary),*args],capture_output=True,env=environment,timeout=10)
  assert b'S4_CLI_ECHO_CANARY' not in r.stdout+r.stderr
  for stream in ['stdout','stderr']:(a.output/(name+'.'+stream+'.txt')).write_bytes(getattr(r,stream))
  row={'id':name,'argv':[str(a.binary),*args],'actual_exit':r.returncode,'expected_exit':expected,'marker':marker,'marker_present':marker.encode() in r.stdout+r.stderr};result['cases'].append(row)
  assert r.returncode==expected and row['marker_present'],name
result['status']='CLI_ORDERING_COMPLETE';(a.output/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'cases':len(result['cases'])}))
