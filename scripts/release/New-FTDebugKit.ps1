#Requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][long]$RunId, [switch]$Isolated)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$repo='Burn2288/Genezis-Platform'
$checkout=(Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$folder=Join-Path (Split-Path $checkout) ".ft-transform-$RunId"
if($RunId -le 0 -or (Test-Path -LiteralPath "$folder/debug-kit.tar.gz")){throw 'Use a new successful FT run'}
$run=gh api "repos/$repo/actions/runs/$RunId" | ConvertFrom-Json
if($run.conclusion -ne 'success' -or $run.event -ne 'push' -or $run.head_branch -ne 'feat/ft-product-transformation-01' -or
   $run.path -ne '.github/workflows/ft-transform.yml' -or $run.head_repository.full_name -ne $repo -or $run.head_sha -cnotmatch '^[0-9a-f]{40}$'){throw 'FT build required'}
$commit=$run.head_sha
function Invoke-FTGit { git -c "safe.directory=$($checkout.Replace('\','/'))" -C $checkout @args }
Invoke-FTGit merge-base --is-ancestor 46c382d9d2a7baadd149020dce037eb7d4fe2b86 $commit
Invoke-FTGit merge-base --is-ancestor $commit HEAD
$meta=@{run=$RunId;commit=$commit;tree=(Invoke-FTGit log -1 --format=%T $commit);epoch=[long](Invoke-FTGit log -1 --format=%ct $commit);isolated=[bool]$Isolated}
if(!(Test-Path -LiteralPath $folder)){New-Item -ItemType Directory -Path $folder | Out-Null}
if((Get-Item -LiteralPath $folder).LinkType){throw 'Refusing linked output'}
$items=(gh api "repos/$repo/actions/runs/$RunId/artifacts" | ConvertFrom-Json).artifacts
foreach($name in 'core','web'){
    $matchesFound=@($items | Where-Object {$_.name -ceq "ft-transform-$name-$RunId"})
    if($matchesFound.Count -ne 1 -or $matchesFound[0].expired){throw 'Artifact unavailable'}
    $artifact=$matchesFound[0]
    $zip=Join-Path $folder "$name.zip"
    if(!(Test-Path -LiteralPath $zip)){gh api "repos/$repo/actions/artifacts/$($artifact.id)/zip" > $zip}
    $hash=(Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()
    if($artifact.digest -cne "sha256:$hash"){throw 'Artifact digest mismatch'}
    $meta[$name+'_artifact']=[long]$artifact.id
    $meta[$name+'_zip']=$hash
}
Invoke-FTGit archive --format=tar "--output=$folder/source.tar" $commit -- Cargo.lock apps/mini-app/package-lock.json apps/mini-app/vendor-lock.json scripts/release/ft_base.py deploy/vds
$meta | ConvertTo-Json -Compress | Set-Content -LiteralPath "$folder/verified.json" -Encoding utf8NoBOM
function ConvertTo-FTLinuxPath([string]$p){
    if($p -notmatch '^C:\\'){throw 'WSL path on C required'}
    '/mnt/c/'+$p.Substring(3).Replace('\','/')
}
$private=$null
try {
    $state=Join-Path $env:LOCALAPPDATA 'Genezis-FT-debug'
    $file=Join-Path $state 'release.dpapi'
    $scope=[Security.Cryptography.DataProtectionScope]::CurrentUser
    if(!$Isolated -and (Test-Path -LiteralPath $file)){
        if((Get-Item -LiteralPath $state).LinkType -or (Get-Item -LiteralPath $file).LinkType){throw 'Key storage link rejected'}
        $private=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file),$null,$scope)
    }else{
        $generator=[Diagnostics.ProcessStartInfo]::new((Get-Command node.exe).Source)
        $generator.UseShellExecute=$false
        $generator.RedirectStandardOutput=$true
        $generator.Environment.Remove('NODE_OPTIONS') | Out-Null
        $generator.ArgumentList.Add('-e')
        $generator.ArgumentList.Add("process.stdout.write(require('node:crypto').generateKeyPairSync('ed25519').privateKey.export({format:'pem',type:'pkcs8'}))")
        $proc=[Diagnostics.Process]::Start($generator)
        $buffer=[IO.MemoryStream]::new()
        $proc.StandardOutput.BaseStream.CopyTo($buffer)
        $proc.WaitForExit()
        if($proc.ExitCode -ne 0 -or $buffer.Length -lt 64){throw 'Key generation failed'}
        $private=$buffer.ToArray()
        [Array]::Clear($buffer.GetBuffer())
        $buffer.Dispose()
        if(!$Isolated){
            if(Test-Path -LiteralPath $state){throw 'Existing key directory without credential'}
            $directory=New-Item -ItemType Directory -Path $state
            $acl=[Security.AccessControl.DirectorySecurity]::new()
            $acl.SetAccessRuleProtection($true,$false)
            $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
            $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
            Set-Acl -LiteralPath $directory.FullName -AclObject $acl
            [IO.File]::WriteAllBytes($file,[Security.Cryptography.ProtectedData]::Protect($private,$null,$scope))
        }
    }
    $start=[Diagnostics.ProcessStartInfo]::new((Get-Command wsl.exe).Source)
    $start.UseShellExecute=$false
    $start.RedirectStandardInput=$true
    foreach($arg in @('-d','Ubuntu-24.04','--','python3','-I','-B',(ConvertTo-FTLinuxPath "$PSScriptRoot\ft_debug_pack.py"),(ConvertTo-FTLinuxPath $folder))){$start.ArgumentList.Add($arg)}
    $packer=[Diagnostics.Process]::Start($start)
    $packer.StandardInput.BaseStream.Write($private)
    $packer.StandardInput.Close()
    $packer.WaitForExit()
    if($packer.ExitCode -ne 0){throw 'FT package failed'}
}finally{
    if($private){[Array]::Clear($private)}
}
