"""Bind reproducible delivery reports without embedding their own future Git SHA.

First project checks on a complete candidate; package/commit the projections.
Then rerun all three raw checks on that exact final commit and use --verify.
Equality proves that the committed projections are also true of the final tree.
Raw checks identify the exact commit; the outer immutable handoff binds that SHA.
This helper neither runs product code nor transfers packaging checks from source.
"""
import argparse
import hashlib
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def project(args):
    packaging, links, guard = [load(p) for p in (args.packaging, args.links, args.guard)]
    delivery = args.delivery_sha
    assert len(delivery) == 40 and all(c in '0123456789abcdef' for c in delivery)
    assert packaging['source_commit'] == delivery
    assert links['source_sha'] == delivery
    assert guard['delivery_sha'] == delivery
    assert guard['source_sha'] == args.source_sha
    assert packaging['source_tree'] == guard['delivery_tree']
    assert packaging['failures'] == [] and links['failures'] == []
    assert guard['failures'] == []
    assert packaging['manifest_status'] == 'READY_FOR_D2_REAUDIT'
    assert packaging['historical_entries_preserved'] == 580
    assert guard['result'] == 'APPLICABLE_WITHIN_DECLARED_SCOPE'
    assert guard['nonreport_repository_entries_unchanged'] is True
    policy = load(args.policy)
    assert set(guard['report_only_paths']) == set(policy['report_only_paths'])
    assert len(policy['report_only_paths']) == 12
    assert set(guard['changes']) <= set(policy['report_only_paths'])
    binding = {
        'delivery': 'ENCLOSING_DELIVERY_COMMIT_BOUND_BY_IMMUTABLE_AUDITOR_HANDOFF',
        'procedure': 'After commit, rerun raw manifest/link/whole-Git checks on that exact SHA and verify these projections with --verify; no further edit is needed.',
        'self_sha': 'NOT_EMBEDDED_NO_SELF_REFERENCE',
        'projection_checker_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'runtime': 'NOT_RUN', 'achieved_level': 'NONE',
    }
    byte_result = dict(binding, scope='FRESH_DELIVERY_RAW_GIT_BYTES_PATHS_HISTORY_AND_LOCAL_LINKS',
                       manifest_status=packaging['manifest_status'],
                       payloads=packaging['payloads'], historical_entries_preserved=580,
                       manifest_self_excluded=packaging['manifest_self_excluded'],
                       byte_checker_sha256=packaging['checker_sha256'],
                       link_checker_sha256=links['checker_sha256'],
                       local_link_counts=links['counts'], failures=[],
                       external_http_links='NOT_CHECKED_BY_LOCAL_LINK_VALIDATOR',
                       limits='Bytes/path sets/mode/kind/blob/history/local Markdown destinations/fragments only. No semantic/runtime/HTTP acceptance.')
    applicability = dict(guard)
    applicability.pop('delivery_sha')
    applicability.pop('delivery_tree')
    applicability.update(binding)
    applicability['external_dependency_boundary'] = 'Actual validator invocation closures/reuse are recorded by S5 FINAL_USED_INPUTS and FINAL_QUALIFICATION on their observed environment; this Git guard does not independently prove external-package immutability or transfer cloud results to a different interpreter.'
    return byte_result, applicability


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('packaging','links','guard','policy','packaging-output','applicability-output'):
        p.add_argument('--'+name, type=Path, required=True)
    p.add_argument('--source-sha', required=True)
    p.add_argument('--delivery-sha', required=True)
    p.add_argument('--verify', action='store_true')
    a = p.parse_args()
    values = project(a)
    paths = (a.packaging_output, a.applicability_output)
    if a.verify:
        assert all(load(path) == value for path,value in zip(paths,values)), 'Committed projection differs from actual final-delivery checks'
    else:
        for path,value in zip(paths,values):
            path.write_text(json.dumps(value,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='')
    print(json.dumps({'mode':'VERIFY_FINAL_COMMITTED_REPORTS' if a.verify else 'PROJECT_CANDIDATE_REPORTS',
                      'checked_delivery_sha':a.delivery_sha,'source_sha':a.source_sha,'matched':True,
                      'product_runtime':'NOT_RUN'}))


if __name__ == '__main__':
    main()
