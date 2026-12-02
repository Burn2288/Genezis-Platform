$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path .dev01-checkout).Path.Replace('\', '/')
$source = '5ea7d559705d36c132706d2bafbe35579a091a76'
$evidence = '15f76fd7a3c750ee21c31fe6a05267f219c1d753'
$prefix = 'docs/development/DEV-06/CORRECTION-R2/evidence/stream-5/focused/'
function Read-Focused([string] $File) {
    $data = git -c "safe.directory=$repo" -c core.longpaths=true -C $repo show "${evidence}:${prefix}$File"
    if ($LASTEXITCODE -ne 0) { throw "Git read failed for $File" }
    return ($data -join "`n")
}
$focused = Read-Focused 'RESULT.json' | ConvertFrom-Json
if ($focused.source_candidate -ne $source -or $focused.source_tree -ne 'b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6') { throw 'Source mismatch' }
$native = Read-Focused 'r2/RESULT.json' | ConvertFrom-Json
$expected = @('matched','mismatch','invalid_matched','invalid_mismatch','expired_matched','expired_mismatch','exact_whitespace','trim_mismatch','unicode_mismatch','lifecycle')
if ((Compare-Object $expected $native.cases.case) -or $native.cases.Count -ne 10) { throw 'Case inventory mismatch' }
foreach ($case in $native.cases) {
    if ($case.status -ne 'R2_REAL_INSTALLED_CASE_PASS' -or $case.ready -ne $false -or
        $case.exec_calls -ne 1 -or $case.network_calls -ne 0 -or $case.write_open_attempts -ne 0 -or
        $case.candidate_executed -ne $false -or $case.secret_file_uid -ne 10001 -or $case.readonly_roots -ne $true) {
        throw "Unexpected native result for $($case.case)"
    }
}
$mismatch = Read-Focused 'r2/cases/A201-mismatch/syscalls.txt'
$match = Read-Focused 'r2/cases/A201-matched/syscalls.txt'
if ($mismatch.Contains('run/genezis-r2/secrets-') -or -not $match.Contains('run/genezis-r2/secrets-a')) {
    throw 'Mismatch/match secret access control failed'
}
$base = 'r2/cases/A202-lifecycle/'
$markers = @{}
foreach ($row in [regex]::Matches((Read-Focused ($base+'stderr.txt')), 'R2_SECRET_PORT_PHASE=(\w+) unix_ns=(\d+)')) {
    $markers[$row.Groups[1].Value] = [long]$row.Groups[2].Value
}
$trace = (Read-Focused ($base+'syscalls.txt')) -split "`n"
function Select-Phase([string] $Begin, [string] $End) {
    if (-not $markers.ContainsKey($Begin) -or -not $markers.ContainsKey($End)) { throw 'Missing phase marker' }
    $low = [decimal]$markers[$Begin] / 1000000000 - 0.000002
    $high = [decimal]$markers[$End] / 1000000000 + 0.000002
    return ($trace | Where-Object {
        $_ -match '^(?:\d+\s+)?(\d+\.\d+)\s+' -and
        [decimal]::Parse($Matches[1], [cultureinfo]::InvariantCulture) -ge $low -and
        [decimal]::Parse($Matches[1], [cultureinfo]::InvariantCulture) -le $high
    }) -join "`n"
}
$bValid = Select-Phase 'T02_B_VALID_BEGIN' 'T02_B_VALID_END'
$bMissing = Select-Phase 'T04_B_MISSING_BEGIN' 'T04_B_MISSING_END'
$hit = Select-Phase 'T06_CACHE_HIT_BEGIN' 'T06_CACHE_HIT_END'
$expired = Select-Phase 'T06_CACHE_EXPIRED_BEGIN' 'T06_CACHE_EXPIRED_END'
if (-not $bValid -or -not $bMissing -or -not $hit -or -not $expired -or
    $bValid.Contains('run/genezis-r2/secrets-b') -or $bMissing.Contains('run/genezis-r2/secrets-b') -or
    $hit -match '\bopenat2?\(.*(?:R2_ordinary|R2_recovery)' -or -not $expired.Contains('R2_ordinary')) { throw 'Lifecycle trace check failed' }
$seconds = [decimal]($markers['T06_CACHE_EXPIRED_BEGIN'] - $markers['T06_CACHE_INITIAL']) / 1000000000
if ($seconds -lt 60) { throw 'Insufficient elapsed time' }
$rows = Read-Focused 'FOCUSED_ACCEPTANCE_ROWS.json' | ConvertFrom-Json
$pending = @($rows | Where-Object actual -eq 'PENDING_FULL_CI')
if ($rows.Count -ne 14 -or @($rows.id | Sort-Object -Unique).Count -ne 14 -or $pending.Count -ne 1 -or
    $pending[0].id -ne 'A2-01-T06' -or @($rows | Where-Object actual -eq 'FOCUSED_NATIVE_PASS').Count -ne 13) { throw 'Acceptance matrix mismatch' }
[ordered]@{
    source = $source; evidence_commit = $evidence; powershell = $PSVersionTable.PSVersion.ToString()
    native_execution_by_auditor = $false; focused_cases = $native.cases.Count
    focused_acceptance_rows = 13; pending_full_ci = $pending[0].id
    matching_control_observed_secret_root = $true; mismatch_observed_secret_root = $false
    refused_root_b_selection_observed = $false; cache_hit_reopen_observed = $false
    expiry_reload_observed = $true; elapsed_seconds_from_initial_phase = $seconds
} | ConvertTo-Json
