"""Deterministic source-only artifact/program inventory. Never run product tests."""
import argparse
import json
from pathlib import Path

HERE='docs/development/DEV-06/'
ROOT=Path(__file__).resolve().parents[4]
BASE=ROOT/HERE

def inventories():
    prefix=HERE+'evidence/final/'
    legacy=json.loads((ROOT/'docs/development/DEV-05/CORRECTION-R1/evidence/artifact_paths.json').read_bytes())['final_paths']
    old_prefix='docs/development/DEV-05/CORRECTION-R1/evidence/final/'
    paths=[prefix+'legacy/'+path.removeprefix(old_prefix) for path in legacy]
    own=['RESULT.json','SOURCE_INPUTS.json','REQUIREMENTS_RESULTS.json','startup-material/material.json','startup-material/provenance.json']
    for id in ('signing_versions','legacy','test_inventory','integration_binary','real_secrets','startup_clock','startup_material','startup','privacy_guard'):
        own += ['logs/'+id+'.'+stream+'.txt' for stream in ('stdout','stderr')]
    own += ['secrets/RESULT.json']
    for id in ('image','volume_0','volume_1','provision','check','resolver','rotate','ttl','cleanup'):
        own += ['secrets/'+id+'.'+stream+'.txt' for stream in ('stdout','stderr')]
    own += ['startup/RESULT.json','startup/image.stdout.txt','startup/image.stderr.txt']
    for case in ('valid','pilot','invalid_config','invalid_release','missing_secret'):
        folder='startup/cases/'+case+'/'
        own += [folder+name for name in ('stdout.txt','stderr.txt','syscalls.txt')]
        for id in ['volume_'+key for key in ('release','context','registry','trusted','input','secrets','evidence')]+['provision','execute','copy','remove_container','cleanup']:
            own += [folder+id+'.'+stream+'.txt' for stream in ('stdout','stderr')]
    own += ['r2/RESULT.json','r2/image.stdout.txt','r2/image.stderr.txt']
    for id in ('r2_material','r2_acceptance','r2_binary_release','r2_binary_secret'):
        own += ['logs/'+id+'.'+stream+'.txt'for stream in ('stdout','stderr')]
    from r2_environment import A201
    for group,case in [('A201',case)for case in A201]+[('A202','lifecycle')]:
        folder='r2/cases/'+group+'-'+case+'/'
        own += [folder+name for name in ('stdout.txt','stderr.txt','syscalls.txt')]
        for id in ['volume_'+key for key in ('release','context','registry','trusted','input','secrets_a','secrets_b','evidence')]+['provision','execute','copy','remove_container','cleanup']:
            own += [folder+id+'.'+stream+'.txt'for stream in ('stdout','stderr')]
    own += ['R2_ACCEPTANCE_RESULTS.json']
    paths += [prefix+path for path in own]
    assert len(paths)==len(set(paths))
    inputs={HERE+'evidence/program_paths.json',HERE+'evidence/artifact_paths.json',HERE+'REQUIREMENTS_MATRIX.md',
            HERE+'API_SEAMS.md','crates/runtime/tests/dev06_config_runtime.rs',
            'docs/d2/v2/schemas/deployment-config.schema.json','docs/d2/v2/BUILD_RUN_CONFIG.md'}
    for folder in ('fixtures','evidence'):
        for path in (BASE/folder).iterdir():
            if path.is_file():inputs.add(path.relative_to(ROOT).as_posix())
    for stage in range(1,6):
        for path in (ROOT/f'docs/development/DEV-{stage:02d}').rglob('program_paths.json'):
            inputs.add(path.relative_to(ROOT).as_posix())
            inputs.update(json.loads(path.read_bytes()))
    inputs.update(['crates/runtime/tests/dev06_r2_release_binding.rs','crates/runtime/tests/dev06_r2_secret_port.rs','docs/development/DEV-05/fixtures/generate.py','docs/development/DEV-05/evidence/custody.py',
                   'docs/development/DEV-05/evidence/Dockerfile'])
    return {'final_paths':paths},sorted(inputs)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check',action='store_true')
    args=parser.parse_args()
    artifacts,program=inventories()
    for name,value in [('artifact_paths.json',artifacts),('program_paths.json',program)]:
        data=(json.dumps(value,indent=2)+'\n').encode();target=BASE/'evidence'/name
        if args.check:assert target.read_bytes()==data,'inventory differs: '+name
        else:target.write_bytes(data)
    print(json.dumps({'artifacts':len(artifacts['final_paths']),'program_inputs':len(program),'source_only':True}))
