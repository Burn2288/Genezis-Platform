"""Finite freeze-plan/population/evidence alignment; not global source qualification."""
import argparse,csv,hashlib,json,subprocess
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--owned-root',type=Path);p.add_argument('--source-sha',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();D=a.owned_root or a.root;E=D/'evidence/stream-5';checks=[]
    def read(p):return json.loads(p.read_text())
    def table(p):return list(csv.DictReader(p.open()))
    def check(id,value,expected):checks.append(dict(id=id,observed=value,expected=expected,matched=value==expected))
    populations={'notes':len(read(E/'QUALIFICATION_PERSONAL_FEATURE_NOTES.json')['rows']),'gaps':len(read(E/'FINALQ_GAP_DISPOSITIONS_ba41de7.json')['rows']),'original_routes':len(read(E/'QUALIFICATION_PERSONAL_CLEANROOM_c55cb12.json')['flows']),'later_traces':len(read(E/'FINALQ_CLEANROOM_TRACES_4d7cae5.json')['flows'])}
    check('distinct-populations',populations,dict(notes=105,gaps=59,original_routes=15,later_traces=19))
    levels=table(D/'IMPLEMENTATION_LEVEL_MATRIX.csv');notes=read(E/'QUALIFICATION_PERSONAL_FEATURE_NOTES.json')['rows'];features={r['feature_id']for r in notes}
    check('authored-accepted-criteria',sum(r['feature_id']in features for r in levels),315);check('all420-levels-NONE',len(levels)==420 and all(r['achieved_level']=='NONE'for r in levels),True)
    check('gates24',len(table(E/'GATES_24_SEED.csv')),24);check('historical-checklist30',len(table(E/'CLOSURE_30_SEED.csv')),30)
    expected=['D2-A%02d'%i for i in range(1,11)]+['O-01','GOV-01']+['DOC-P%02d'%i for i in range(1,9)]
    plan=read(E/'RESUME_01_FINAL_CHECK_PLAN.json');check('all20-disposition-IDs',sorted(plan['dispositions']),sorted(expected));check('original12weights',[r['weight']for r in plan['doc_areas']],[7,8,12,14,8,10,10,8,8,5,6,4])
    selection=read(E/'RESUME_01_INPUT_SELECTION.json');check('exact12outputs',len(selection['non_consumed_outputs']),12)
    for row in plan['steps']:check('script:'+row['id'],(D/'evidence/stream-5/checks'/row['script']).is_file(),True)
    fields=table(D/'FIELD_ACCEPTANCE_MATRIX.csv');by={r['field_acceptance_id']:r for r in fields};check('1399-stable-IDs',len(by),1399)
    baseline=json.loads(json.dumps([]))
    import io
    raw=subprocess.check_output(['git','show','8f3383b0923dab5f3686fc6efc6fde6314467dac:docs/d2/v2/FIELD_ACCEPTANCE_MATRIX.csv'])
    baseline=list(csv.DictReader(io.StringIO(raw.decode())))
    for row in baseline:
        number=int(row['field_acceptance_id'].split('-')[-1])
        if number>630:continue
        current=by[row['field_acceptance_id']];check('baseline:'+row['field_acceptance_id'],all(row[k]==current[k]for k in ['entity','field','schema_pointer','baseline_actual_constraints']),True)
    deps=read(E/'RESUME_01_CHANGED_INPUT_DEPENDENCIES.json');check('no-current-source-blockers',deps['current_source_gaps'],[])
    source=read(a.root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json');targets=table(a.root/'TRANSITION_RESULT_TARGETS.csv')
    for id,states in [('ST-277',['PENDING']),('ST-278',['APPROVED','DECLINED'])]:
        check(id+':canonical-full-states',sorted(r['target_state']for r in source['transition_cases']if r['transition_id']==id),sorted(states));check(id+':single-result',sum(r['transition_id']==id for r in targets),1)
    report=dict(source_sha=a.source_sha,scope='FREEZE_ALIGNMENT_ONLY_NOT_GLOBAL_QUALIFICATION',checks=checks,owned_input_root='SOURCE'if D.resolve()==a.root.resolve()else'SPLIT_OWNED_PREPARATION_PENDING_INTEGRATION',runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED')
    a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(dict(alignment_checks=len(checks),mismatches=sum(not r['matched']for r in checks))))
    return any(not r['matched']for r in checks)

if __name__=='__main__':raise SystemExit(main())
