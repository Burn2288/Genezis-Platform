# Ключи единственного владельца на Windows · FUNCTIONAL_TEST

Только после отдельного решения владельца. Инструкция не создаёт ключей сама. Работать локально на доверенной Windows, вне записи экрана, синхронизации, Git и Remote Play. Закрыть удалённый доступ к рабочему столу. Нужны два локальных защищённых расположения, одно из них съёмное зашифрованное NTFS для cold. Букву диска E заменить фактической. Не использовать сетевой диск. Если носителя нет, отложить создание cold до подготовки защищённого хранения. Новая машина не требуется.

## 1. Подготовить каталоги в PowerShell от своего пользователя

```powershell
$ErrorActionPreference = 'Stop'
$node = (Get-Command node.exe -ErrorAction SilentlyContinue).Source
if (!$node) { $node = "$HOME\.cache\codex-runtimes\codex-primary-runtime\dependencies\node\bin\node.exe" }
& $node --version
if ($LASTEXITCODE -ne 0) { throw 'Node unavailable' }
$local = Join-Path $env:LOCALAPPDATA 'Genezis-owner-v1'
$cold = 'E:\Genezis-cold-v1'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
foreach ($dir in @($local,$cold)) {
    if (Test-Path -LiteralPath $dir) { throw 'Use a new private directory' }
    New-Item -ItemType Directory -Path $dir | Out-Null
    icacls.exe $dir /inheritance:r /grant:r "*${sid}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F'
    if ($LASTEXITCODE -ne 0) { throw 'ACL error' }
    (Get-Acl -LiteralPath $dir).Access | Select-Object IdentityReference,FileSystemRights
}
```

Остановиться, если доступ есть у посторонних или каталоги синхронизируются. В текущем окружении обнаружен Node 24.24.0. Дополнительные npm-пакеты не нужны.

## 2. Выполнить один раз в том же окне

```powershell
@'
const fs = require('node:fs'), path = require('node:path'), crypto = require('node:crypto');
const [local,cold] = process.argv.slice(2);
const write = (dir,file,data) => fs.writeFileSync(path.join(dir,file),data,{flag:'wx',mode:0o600});
const keys = ['issuer','release','cold'].map(() => crypto.generateKeyPairSync('ed25519'));
const pub = keys.map(k => Buffer.from(k.publicKey.export({format:'jwk'}).x,'base64url'));
if (new Set(pub.map(b=>b.toString('hex'))).size !== 3 || pub.some(b=>b.length!==32)) throw Error('pins');
const pem = k => k.privateKey.export({format:'pem',type:'pkcs8'});
const seed = Buffer.from(keys[0].privateKey.export({format:'jwk'}).d,'base64url');
if (seed.length!==32) throw Error('seed');
write(cold,'recovery-private.pem',pem(keys[2]));
write(local,'issuer.seed',seed.toString('base64'));
seed.fill(0);
write(local,'release-private.pem',pem(keys[1]));
write(local,'release-public.pem',keys[1].publicKey.export({format:'pem',type:'spki'}));
write(local,'pins.json',JSON.stringify({mode:'single-owner-v1',issuer:pub[0].toString('base64'),cold:pub[2].toString('base64')}));
write(cold,'public-fingerprints.txt',pub.map((b,i)=>['issuer','release','cold'][i]+' '+crypto.createHash('sha256').update(b).digest('hex')).join('\n'));
'@ | & $node - $local $cold
if ($LASTEXITCODE -ne 0) { throw 'Key generation failed' }
```

При отказе не перезаписывать файлы и не смешивать частичные комплекты. Сверить SHA256 сырых 32-байтных публичных ключей с отдельной записью при переносе. Извлечь носитель cold и убрать офлайн. Приватные файлы сами по себе не зашифрованы, защищать их на уровне накопителя.

## 3. Последующее использование

- На том же компьютере в локальном изолированном Linux x86_64 (например, локальная VM) перенести только нужные файлы в закрытую файловую систему Linux без общих папок. Не использовать облачную машину. Установить root 0700 на рабочий каталог, 0600 на файлы. Проверить SHA256 CLI и комплект по отчёту до доступа к ключам.
- Только локально использовать issuer.seed с offline CLI issue и release-private.pem с ft_package.sh. Не копировать эти файлы на VDS или в резервный архив CI. Cold не подключать к Linux и VDS.
- Для последующей установки передаются публичные pins.json, отдельно сверенный release-public.pem, подписанный комплект и подготовленные разрешения по [runbook](FT_CONTINUOUS_RUNBOOK.md). Не передавать приватные файлы, их содержимое или снимки экрана в чат. После подготовки убрать временные закрытые копии из локальной VM и исключить их из снимков VM.
