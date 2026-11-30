"""Explicit requirement-to-execution bindings; unavailable evidence never passes."""
import json
from pathlib import Path

STATIC = 'dev06_a_h_independent_static_corpus'
FILES = 'dev06_g_h_m_real_uid10001_resolver_filesystem_corpus'
START = 'dev06_f_k_l_m_real_installed_startup_never_grants_ready'
TTL = 'dev06_i_real_cache_expires_without_extending_on_hit'
UNIT = 'config_snapshot::lifecycle_tests::'
SECRET = 'secret_resolver::linux::tests::'
BINDINGS = {
 'A01':[STATIC], 'A02':[START],
 'B01':['dev06_b_all_defaults_have_independent_schema_provenance','dev06_e_modes_are_assertions_and_listener_plans_are_consistent'],
 'B02':['dev06_b_c_effective_provenance_and_paths_are_not_interpolated','effective_config::tests::immutable_shared_source_and_all_default_origins_are_retained'],
 'C01':[STATIC], 'C02':['dev06_b_c_effective_provenance_and_paths_are_not_interpolated',START],
 'D01':['dev06_d_reader_consumes_at_most_65537_bytes',STATIC], 'D02':[STATIC],
 'E01':['dev06_e_modes_are_assertions_and_listener_plans_are_consistent',START], 'E02':[STATIC],
 'F01':[STATIC], 'F02':[START], 'G01':[STATIC,FILES],
 'G02':['dev06_g_recovery_refs_keep_their_distinct_grammar',FILES], 'G03':[FILES],
 'H01':[FILES], 'H02':[FILES,SECRET+'exact_service_custody_and_metadata_policy'],
 'H03':[FILES,SECRET+'configured_root_path_is_absolute_normal_and_never_url_decoded',SECRET+'nested_selection_refuses_intermediate_symlink_and_mount_escape'],
 'H04':[SECRET+'actual_reads_are_exact_bounded_and_fail_closed_on_io',SECRET+'exact_service_custody_and_metadata_policy'],
 'I01':[FILES,TTL,SECRET+'monotonic_ttl_reference_version_and_explicit_authority_revocation'],
 'I02':[FILES,SECRET+'recovery_cache_is_typed_versioned_and_revocation_applies_before_cache',START],
 'J01':['dev06_b_j_all_effective_field_classes_match_independent_table'],
 'J02':['dev06_j_exact_versions_and_complete_hot_static_comparison',UNIT+'snapshot_activation_reload_and_rejection_preserve_old_readers'],
 'J03':['dev06_j_exact_versions_and_complete_hot_static_comparison',UNIT+'full_effective_changes_require_exact_increase_and_static_restart'],
 'J04':[UNIT+'snapshot_activation_reload_and_rejection_preserve_old_readers',START],
 'K01':['config_snapshot::cell::tests::rejection_preserves_complete_previous_snapshot_and_old_readers',UNIT+'snapshot_activation_reload_and_rejection_preserve_old_readers',START],
 'K02':['config_snapshot::cell::tests::rejection_preserves_complete_previous_snapshot_and_old_readers',UNIT+'snapshot_activation_reload_and_rejection_preserve_old_readers'],
 'L01':['dev06_k_l_invalid_config_precedes_unavailable_release_and_snapshot_stays_empty',START,UNIT+'startup_stages_fail_in_order_without_ready_or_value_echo'],
 'L02':[START], 'M01':['dev06_m_static_debug_and_errors_never_retain_private_markers',FILES,START],
 'M02':['PRIVACY_GUARD',START], 'N01':['ALL209_AND_DISCOVERED_TESTS'],
 'N02':['LEGACY_COUNTS'], 'N03':['SOURCE_TREE_VERIFIED'], 'N04':[START,'LEGACY_COUNTS'],
}


def evaluate(path: Path, passed, startup, secrets):
    executed = set(passed)
    files = secrets.get('status') == 'REAL_UID10001_RESOLVER_COMPONENT_PASS'
    if files:
        executed.add(FILES)
    if files and secrets.get('real_ttl_60_seconds') == 'PASS':
        executed.add(TTL)
    rows = startup.get('cases', [])
    if startup.get('status') == 'REAL_INSTALLED_STARTUP_CASES_COMPLETE' and len(rows) == 5:
        executed.add(START)
    # These gate tokens are supplied by run_checks only after their assertions.
    output = []
    for row in json.loads(path.read_bytes()):
        names = BINDINGS.get(row['id'], [])
        missing = [name for name in names if name not in executed]
        refs = []
        if any(name not in (FILES,TTL,START) for name in names):refs.append('legacy/regression/logs/workspace_tests.stdout.txt')
        if FILES in names:refs.append('secrets/resolver.stdout.txt')
        if TTL in names:refs.append('secrets/ttl.stdout.txt')
        if START in names:refs.extend(['startup/RESULT.json','startup/cases/valid/syscalls.txt','startup/cases/invalid_config/syscalls.txt','startup/cases/invalid_release/syscalls.txt'])
        if 'PRIVACY_GUARD' in names:refs.append('logs/privacy_guard.stdout.txt')
        if 'SOURCE_TREE_VERIFIED' in names:refs.append('SOURCE_INPUTS.json')
        output.append({**row,'actual':'PASS' if names and not missing else 'NOT_RUN',
                       'executed_bindings':[name for name in names if name in executed],
                       'missing_bindings':missing,'evidence':refs,
                       'scope':'DEV06 component mechanism and fail-closed unavailable ports; no production READY or durable authority'})
    assert {row['group'] for row in output} == set('ABCDEFGHIJKLMN')
    return output
