"""Independent finite Fraction/regex/metamorphic oracles; synthetic inputs only."""
import json,random,re
from fractions import Fraction
from decimal import Decimal
from copy import deepcopy

def generate(schema):
    rows=[]
    def add(id,group,op,expected,**kw): rows.append(dict(id=id,group=group,op=op,expected=expected,**kw))
    rng=random.Random(606041)
    # Long coefficients/decimal scales not the existing 1..128 native-order matrix.
    tokens=[]
    for i in range(90):
        coefficient=str(rng.randrange(10**(8+i%61),10**(9+i%61)))
        exp=rng.randrange(0,181)
        tokens.extend([coefficient+'e'+str(exp),coefficient+'000.00e'+str(exp-3)])
    for i in range(240):
        a,b=rng.choice(tokens),rng.choice(tokens)
        x,y=Fraction(Decimal(a)),Fraction(Decimal(b));order=(x>y)-(x<y)
        add(f'fraction_order_{i:03}','numeric_ord','cmp',{'ord':order,'equal':x==y},a=a,b=b)
    for n in [32,127,512]:
        e=int('9'*n)
        for suffix, a,b,order in [('carry_equal','10000e'+str(e),'1e'+str(e+4),0),('virtual_suffix','1e'+str(e),'999e'+str(e-3),1),('coefficient_tail','123456789012345678901e'+str(e),'123456789012345678900e'+str(e),1)]:
            add(f'compact_{n}_{suffix}','compact_ord','cmp',{'ord':order,'equal':order==0},a=a,b=b)
    props=schema['properties']
    base={'deployment_id':'cross-s4-synthetic','region_id':'cross-region','config_version':1,'environment':'synthetic','process_mode':'all','secrets_root':'/nonexistent/cross-s4-secrets','public_origin':'http://127.0.0.1:8080','assets_dir':'/nonexistent/cross-assets','migration_dir':'/nonexistent/cross-migrations','allowed_browser_origins':['http://127.0.0.1:8080'],'webauthn_rp_id':'127.0.0.1','op_public_origin':'https://cross-op.example.invalid','op_bind':'127.0.0.1:8443','op_session_hash_key_version':1,'session_credential_hash_key_version':1}
    for field in props:
        if field.endswith('_ref'):base[field]='file:///cross_synthetic?version=1'
        if field.endswith('_sha256'):base[field]='a'*64
    wire=lambda x:json.dumps(x,ensure_ascii=False,separators=(',',':'))
    defaults={k:v['default'] for k,v in props.items() if 'default' in v}
    # Simultaneous all-default materialization plus CLI assertions in each process mode.
    for m in ['ingress','worker','all']:
        before=deepcopy(base);before['process_mode']=m
        after=dict(before,**defaults)
        wanted={k:'File' for k in defaults};wanted['process_mode']='CliAssertion'
        add(f'all_defaults_{m}','defaults_provenance','diff',{'accepted':True,'changes':[],'provenance_subset':wanted},before=wire(before),after=wire(after),cli_mode=m)
    numeric=['config_version','op_session_hash_key_version','session_credential_hash_key_version']
    for i,token in enumerate(['184467440737095516160.000e-1','0.'+'0'*1000+'1e1001']):
        before=deepcopy(base)
        reference='18446744073709551616' if i==0 else '1'
        b,a=wire(before),wire(before)
        for f in numeric:
            b=b.replace('"'+f+'":1','"'+f+'":'+reference)
            a=a.replace('"'+f+'":1','"'+f+'":'+token)
        add(f'three_versions_equivalent_{i}','effective_numeric','diff',{'accepted':True,'changes':[]},before=b,after=a)
    # Per-field typed recovery dispatch and 16/17-digit boundary, including optional refs.
    for f in sorted(k for k in props if k.endswith('_ref')):
        recovery=f in ('recovery_profile_ref','recovery_policy_ref')
        for digits in [16,17]:
            after=deepcopy(base);after[f]='file:///cross_synthetic?version='+'9'*digits
            accept=not recovery or digits==16
            add(f'dependency_{f}_{digits}','dependency_dispatch','effective',{'accepted':accept,'dependency_kind':(f,'recovery' if recovery else 'secret')} if accept else {'accepted':False},raw=wire(after))
    refs=[]
    for size in [127,128,129]:
        for depth in [1,2]:
            for digits in [16,17]:refs.append('file:///'+'/'.join(['k'*size]*depth)+'?version='+'9'*digits)
    refs += ['file:///cross_a//b?version=7','file:///cross_a/b/?version=7','file:///cross_a/./b?version=7','file:///cross_a/%5fb?version=7','file:///cross_а?version=7','file:///cross_a?vers%69on=7','file:///cross_a?version=7\r',' file:///cross_a?version=7']
    for i,raw in enumerate(refs):
        for recovery in [False,True]:
            pattern=props['recovery_profile_ref' if recovery else 'database_ref']['pattern']
            lexical=re.fullmatch(pattern,raw) is not None
            key=raw.removeprefix('file:///').split('?version=')[0]
            normalized=all(c and c not in ('.','..') for c in key.split('/'))
            accept=lexical and (len(raw)<=256 if recovery else True) and normalized
            add(f'grammar_product_{i}_{recovery}','grammar_parity','ref',{'accepted':accept},raw=raw,recovery=recovery,schema_lexical=lexical)
    return rows
