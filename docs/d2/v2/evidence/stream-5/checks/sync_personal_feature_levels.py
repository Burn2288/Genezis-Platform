"""Apply personally authored three-level oracles; never generate semantic verdicts."""
import csv,json
from pathlib import Path
root=Path('docs/d2/v2');notes=json.loads((root/'evidence/stream-5/QUALIFICATION_PERSONAL_FEATURE_NOTES.json').read_text())['rows'];by={r['feature_id']:r for r in notes};assert len(by)==len(notes)
p=root/'IMPLEMENTATION_LEVEL_MATRIX.csv'
with p.open(newline='')as f:rows=list(csv.DictReader(f))
cols=list(rows[0]);extra=['qualification_previous_finite_exit_criteria','qualification_review_source','qualification_personal_review','qualification_exact_gap']
cols += [c for c in extra if c not in cols]
for row in rows:
 note=by.get(row['feature_id'])
 if not note:continue
 row['qualification_previous_finite_exit_criteria']=row.get('qualification_previous_finite_exit_criteria')or row['finite_exit_criteria']
 row.update(finite_exit_criteria=note['finite_three_level_oracles'][row['target_level']],qualification_review_source=note['source_cut'],qualification_personal_review='S5 personally authored chain review; no runtime/independentPASS',qualification_exact_gap='; '.join(note['concrete_gaps'])or'No distinct documentary gap identified in personally read source; future execution gates remain')
 assert row['achieved_level']=='NONE'
with p.open('w',newline='')as f:w=csv.DictWriter(f,fieldnames=cols,lineterminator='\n');w.writeheader();w.writerows(rows)
print(json.dumps({'reviewed_features':len(by),'reviewed_level_rows':sum(r['feature_id']in by for r in rows),'total_level_rows':len(rows),'all_achieved_NONE':all(r['achieved_level']=='NONE'for r in rows)}))
