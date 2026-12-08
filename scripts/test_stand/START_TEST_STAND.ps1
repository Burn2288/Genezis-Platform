param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ForwardArgs
)

$ErrorActionPreference = 'Stop'
$ScriptName = 'START_TEST_STAND.sh'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

function Get-InstalledWslDistros {
    $wslCmd = Get-Command wsl.exe -ErrorAction SilentlyContinue
    if (-not $wslCmd) {
        return @()
    }
    try {
        $raw = & wsl.exe -l -q 2>$null
        if ($LASTEXITCODE -ne 0 -or -not $raw) {
            return @()
        }
        $clean = @()
        foreach ($line in $raw) {
            $trimmed = ($line -replace "`0", '').Trim()
            if ($trimmed -and ($trimmed -notmatch 'Windows Subsystem for Linux has no installed distributions')) {
                $clean += $trimmed
            }
        }
        return $clean
    } catch {
        return @()
    }
}

$distros = Get-InstalledWslDistros
if ($distros.Count -eq 0) {
    Write-Host '================================================================' -ForegroundColor Yellow
    Write-Host '[STAND-01] BLOCKER: WSL2 Linux distribution is not installed.' -ForegroundColor Red
    Write-Host 'genezis-core targets Linux (std::os::unix) and requires WSL2 Ubuntu-24.04 on Windows.'
    Write-Host ''
    Write-Host '[RU] Не найден установленный дистрибутив WSL2. Для запуска тестового стенда STAND-01 на Windows:'
    Write-Host '  1. Установите WSL2 Ubuntu-24.04 (от имени Администратора):'
    Write-Host '       wsl --install -d Ubuntu-24.04'
    Write-Host '  2. Перезагрузите компьютер и установите внутри Ubuntu-24.04:'
    Write-Host '       - Docker Engine (или Docker Desktop с интеграцией WSL2)'
    Write-Host '       - Rust 1.85.0 (rustup toolchain install 1.85.0)'
    Write-Host '       - Node.js 22.14.0 (и npm), python3, openssl, curl'
    Write-Host '  3. После установки запустите стенд повторно:'
    Write-Host '       powershell -ExecutionPolicy Bypass -File scripts/test_stand/START_TEST_STAND.ps1'
    Write-Host '     или напрямую внутри WSL2:'
    Write-Host '       bash scripts/test_stand/START_TEST_STAND.sh'
    Write-Host '================================================================' -ForegroundColor Yellow
    exit 1
}

$wslPathRaw = & wsl.exe wslpath -a ($RepoRoot -replace '\\', '/')
if ($LASTEXITCODE -ne 0 -or -not $wslPathRaw) {
    Write-Error 'Failed to convert repository path via wslpath.'
    exit 1
}
$wslRepo = (($wslPathRaw | Select-Object -First 1) -replace "`0", '').Trim()

$standVars = @(
    'STAND01_PORT',
    'STAND01_PG_PORT',
    'STAND01_DIR',
    'STAND01_CORE_BIN',
    'STAND01_PROVISION_BIN',
    'STAND01_NODE_BIN',
    'STAND01_SKIP_BUILD',
    'STAND01_PG_CONTAINER',
    'STAND01_ALLOW_RESET_ANY'
)
$wslEnvEntries = @()
if ($env:WSLENV) {
    $wslEnvEntries += $env:WSLENV
}
foreach ($varName in $standVars) {
    $val = [Environment]::GetEnvironmentVariable($varName)
    if ($null -ne $val -and $val -ne '') {
        $wslEnvEntries += $varName
    }
}
if ($wslEnvEntries.Count -gt 0) {
    $env:WSLENV = ($wslEnvEntries | Select-Object -Unique) -join ':'
}

$sqReplacement = "'`"'`"'"
$escapedRepo = $wslRepo.Replace("'", $sqReplacement)
$argTokens = @()
foreach ($a in $ForwardArgs) {
    $esc = $a.Replace("'", $sqReplacement)
    $argTokens += "'$esc'"
}
$argSuffix = ''
if ($argTokens.Count -gt 0) {
    $argSuffix = ' ' + ($argTokens -join ' ')
}

$bashCmd = "cd '$escapedRepo' && bash scripts/test_stand/$ScriptName$argSuffix"
& wsl.exe -- bash -lc $bashCmd
exit $LASTEXITCODE
