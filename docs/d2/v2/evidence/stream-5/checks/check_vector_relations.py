"""Checks relations inside declared document fixtures, without executing product logic."""
import argparse
import datetime
import json
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--root', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
data = json.loads((args.root / 'examples/CORRECTION_SEMANTIC_CASES.json').read_text())
cases = {case['case_id']: case for case in data['cases']}
checks = []


def compare(name, expected, actual):
    checks.append({'check': name, 'expected': expected, 'actual': actual, 'matches': expected == actual})


for case in cases.values():
    compare(case['case_id'] + ':runtime', 'NOT_RUN', case['runtime'])
    compare(case['case_id'] + ':negative_cases_named', True,
            all('mutation' in row and 'expected' in row for row in case.get('negative', [])))

bootstrap = cases['R1-BOOTSTRAP']
compare('bootstrap has no previous factor', 0, bootstrap['prestate']['factor_count'])
compare('bootstrap creates PENDING enrollment', 'PENDING', bootstrap['positive']['enrollment_state'])
compare('bootstrap review distinct from subject', False,
        bootstrap['prestate']['independent_review']['reviewer'] == bootstrap['prestate']['actor'])
local = cases['R1-LOCAL-PROOF']['positive']
compare('local proof discriminator', 'LOCAL_MUTATION', local['binding']['kind'])
compare('local mutation reference present', True, bool(local['binding']['mutation_id']))
compare('local proof has no external operation', None, local['binding']['operation_id'])
compare('local publish does not create external effect', 0, local['result']['external_effect_count'])
privacy = cases['R1-PRIVACY']
required = {(r['subsystem'], r['store_id'], r['generation']) for r in privacy['prestate']['sealed_consumers']}
actual = {(r['subsystem'], r['store_id'], r['generation']) for r in privacy['positive']['acknowledgments']}
compare('privacy exact manifest members', sorted(required), sorted(actual))
compare('privacy exact global scope', privacy['prestate']['global_scope'], privacy['positive']['scope'])
compare('privacy revisions', True, all(
    row['watermark_revision'] == privacy['prestate']['watermark_revision']
    and row['applied_revision'] >= privacy['prestate']['target_revision']
    for row in privacy['positive']['acknowledgments']))
consumer = cases['R1-CONSUMER']
compare('partial fanout has one old application', 1, len(consumer['prestate']['applications']))
compare('recovered application set unique', 2, len({(row['consumer_id'], row['event_id'])
    for row in consumer['positive']['after_restart']}))
reservation = cases['R1-RESERVATION']
compare('reservation committed total',
        reservation['prestate']['intents_committed'] + reservation['prestate']['reservation']['amount'],
        reservation['positive']['after_commit']['intents_committed'])
compare('plan/outbox correlation', reservation['positive']['after_commit']['plan_id'],
        reservation['positive']['after_commit']['outbox_plan_id'])
flood = cases['R1-ANTIFLOOD']['event_sequence']
compare('sixth distinct message declared threshold', True, flood[5]['match'])
compare('duplicate does not increase declared counter', flood[5]['count'], flood[6]['count'])
compare('duplicate does not emit new threshold fact', False, flood[6]['match'])
defaults = cases['R1-DEFAULTS']['positive']
compare('new submission freezes current revision', defaults['stored_after']['version'],
        defaults['new_submission']['frozen_policy_version'])
compare('old submission stays frozen', 1, defaults['existing_submission']['frozen_policy_version'])
migration = cases['R1-MIGRATION']['positive']['transitions']
compare('migration pause/resume cursor', migration[1]['cursor'], migration[2]['cursor'])
compare('migration revisions strictly increment', [2, 3, 4, 5], [row['version'] for row in migration])
ops = cases['R1-OPS']
for control in ops['calendar_controls']:
    instant = datetime.datetime.fromisoformat(control['at'].replace('Z', '+00:00'))
    observed_open = instant.weekday() < 5 and 7 <= instant.hour < 15
    compare('fixed UTC support ' + control['at'], control['support_open'], observed_open)
compare('RTO four working hours fixture', 4, sum(ops['positive']['work_hours_by_day']))
for control in ops.get('RPO_controls', []):
    incident=datetime.datetime.fromisoformat(control['incident_at'].replace('Z','+00:00'))
    cut=datetime.datetime.fromisoformat(control['snapshot_consistency_cut'].replace('Z','+00:00'))
    verified=datetime.datetime.fromisoformat(control['snapshot_verified_at'].replace('Z','+00:00'))
    compare('RPO verified point precedes failure '+control['snapshot_consistency_cut'],True,verified<=incident)
    compare('RPO consistency cut age '+control['snapshot_consistency_cut'],control['eligible_recovery_point_age_hours'],(incident-cut).total_seconds()/3600)
    compare('RPO eligible cut within24h '+control['snapshot_consistency_cut'],control['within_RPO24h'],(incident-cut).total_seconds()<=24*3600)
retention=data.get('draft_retention_control')
if retention:
    last_write=datetime.datetime.fromisoformat(retention['last_successful_write'].replace('Z','+00:00'))
    expiry=datetime.datetime.fromisoformat(retention['expires_at'].replace('Z','+00:00'))
    compare('draft retention anchored last write',7,(expiry-last_write).days)
    compare('draft read never extends',False,retention['read_extends'])
limit=data.get('OtherNote_limit_control')
if limit:
    compare('OtherNote boundary within120',True,limit['valid_boundary_length']<=limit['maximum_Unicode_scalars'])
    compare('OtherNote121 rejects',False,limit['invalid_boundary_length']<=limit['maximum_Unicode_scalars'])
result = {'scope': 'FINITE_DOCUMENT_FIXTURE_RELATIONS', 'source_subject': data['subject_commit'],
          'foundation_commit': data['foundation_commit'], 'checks': checks,
          'mismatches': [row for row in checks if not row['matches']], 'runtime': 'NOT_RUN',
          'limits': 'Relations among supplied expected fixture values only; no authorizer, detector, transaction or restore procedure executed.'}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'fixture_relation_checks': len(checks), 'mismatches': len(result['mismatches'])}))
raise SystemExit(1 if result['mismatches'] else 0)
