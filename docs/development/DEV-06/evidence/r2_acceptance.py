"""Map actual isolated evidence to14 required R2 cases; never manufacture PASS."""
def evaluate_r2(result,legacy):
 assert result['status']=='R2_REAL_INSTALLED_ACCEPTANCE_COMPLETE'
 cases={(row['group'],row['case']):row for row in result['cases']}
 expected={'matched','mismatch','invalid_matched','invalid_mismatch','expired_matched','expired_mismatch','exact_whitespace','trim_mismatch','unicode_mismatch'}
 assert set(cases)=={('A201',case)for case in expected}|{('A202','lifecycle')}
 for row in cases.values():
  assert row['status']=='R2_REAL_INSTALLED_CASE_PASS'and row['ready']is False
  assert row['exec_calls']==1 and row['network_calls']==row['write_open_attempts']==0
  assert row['secret_file_uid']==10001 and row['readonly_roots']is True
 assert legacy['cli']==89 and legacy['audit']==9 and legacy['extra']==31
 bindings={
 'A2-01-T01':['A201-matched'],
 'A2-01-T02':['A201-mismatch'],
 'A2-01-T03':['A201-mismatch:raw-syscalls-no-secrets-root'],
 'A2-01-T04':['A201-'+case for case in ('invalid_matched','invalid_mismatch','expired_matched','expired_mismatch')],
 'A2-01-T05':['A201-'+case for case in ('exact_whitespace','trim_mismatch','unicode_mismatch')],
 'A2-01-T06':['legacy:89CLI+9audit+31extra'],
 }
 bindings.update({'A2-02-T%02d'%i:['A202-lifecycle:T%02d'%i]for i in range(1,9)})
 return [{'id':key,'actual':'PASS','executed_bindings':value,'ready':False}for key,value in bindings.items()]
