# Ключи единственного владельца на Windows · FUNCTIONAL_TEST

Один владелец, три независимые пары Ed25519. BitLocker необязателен. Работать локально с отключёнными Remote Play, удалённым управлением и записью экрана. Не использовать синхронизируемые каталоги. Не передавать пароли и приватные материалы в чат, GitHub, CI, облачные сессии, проектные архивы или на VDS.

## Подготовка один раз

Вне репозитория создать %LOCALAPPDATA%\Genezis-owner-v1 и D:\Genezis-backup-v1 на NTFS. Для каждого нового пустого каталога в PowerShell от владельца выполнить следующие команды с его путём в $dir.

~~~powershell
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
icacls.exe $dir /inheritance:r /grant:r "*${sid}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F'
if ($LASTEXITCODE) { throw 'ACL error' }
icacls.exe $dir
~~~

Проверить доступ только владельца и SYSTEM. В текущей установке D — отдельный носитель. Если второго диска нет, при первом запуске указать другой защищённый локальный каталог вместо D в команде запуска. Тогда отказ одного диска может уничтожить обе копии. OFFSITE_BACKUP=PENDING_NONBLOCKING до подтверждения хранения вне площадки.

## Создание и проверка

Сохранить блок ниже как keys.cjs в первом каталоге. Запускать локально через Node 24 командой node keys.cjs D:\Genezis-backup-v1 из этого каталога. Заранее сохранить длинную уникальную парольную фразу отдельно от обеих копий, например в менеджере паролей. Одна фраза открывает оба архива и резерв. При утрате фразы обе копии недоступны. Ввод дважды без эха, минимум 16 символов. Не передавать фразу аргументом.

~~~js
const fs=require('node:fs'), p=require('node:path'), c=require('node:crypto'), z=require('node:zlib');
const A=__dirname, B=p.resolve(process.argv[2]), roles=['issuer','release','cold'];
function check(ok){if(!ok) throw Error('stop')}
function ask(prompt){
 return new Promise((resolve,reject)=>{
  const s=process.stdin; check(s.isTTY && process.stdout.isTTY);
  process.stdout.write(prompt); s.setEncoding('utf8'); s.setRawMode(true);
  let value='';
  function input(chunk){
   for(const ch of chunk){
    if(['\r','\n','\x03','\x1b'].includes(ch)){
     s.off('data',input); s.setRawMode(false); s.pause(); process.stdout.write('\n');
     if(ch==='\x03'||ch==='\x1b') reject(Error('cancel')); else resolve(value);
     return;
    }
    if(ch==='\b'||ch==='\x7f') value=Array.from(value).slice(0,-1).join('');
    else if(ch>=' ') value+=ch;
   }
  }
  s.on('data',input); s.resume();
 });
}
const derive=(pass,salt)=>c.scryptSync(pass,salt,32,{N:131072,r:8,p:1,maxmem:268435456});
function seal(pass,name,data){
 const salt=c.randomBytes(16), iv=c.randomBytes(12);
 const e=c.createCipheriv('aes-256-gcm',derive(pass,salt),iv);
 e.setAAD(Buffer.from(name));
 const body=Buffer.concat([e.update(z.gzipSync(JSON.stringify(data))),e.final()]);
 return Buffer.concat([salt,iv,e.getAuthTag(),body]);
}
function open(pass,name,b){
 const d=c.createDecipheriv('aes-256-gcm',derive(pass,b.subarray(0,16)),b.subarray(16,28));
 d.setAAD(Buffer.from(name)); d.setAuthTag(b.subarray(28,44));
 return JSON.parse(z.gunzipSync(Buffer.concat([d.update(b.subarray(44)),d.final()])).toString());
}
module.exports={open};
async function run(){
 for(const dir of [A,B]) check(fs.lstatSync(dir).isDirectory());
 check(fs.realpathSync(A).toLowerCase()!==fs.realpathSync(B).toLowerCase());
 const names=['active-v1.gz.enc','cold-v1.gz.enc'];
 const write=(dir,n,b)=>fs.writeFileSync(p.join(dir,n),b,{flag:'wx',flush:true});
 const read=(dir,n)=>fs.readFileSync(p.join(dir,n));
 const fresh=![A,B].some(dir=>names.some(n=>fs.existsSync(p.join(dir,n))));
 const pass=await ask(fresh?'New passphrase (16+): ':'Verify passphrase: ');
 check(Array.from(pass.trim()).length>=16);
 let expected;
 if(fresh){
  check(pass===await ask('Repeat passphrase: '));
  const k=roles.map(()=>c.generateKeyPairSync('ed25519'));
  const pub=k.map(x=>Buffer.from(x.publicKey.export({format:'jwk'}).x,'base64url'));
  check(new Set(pub.map(x=>x.toString('hex'))).size===3 && pub.every(x=>x.length===32));
  const pem=i=>k[i].privateKey.export({format:'pem',type:'pkcs8'});
  const seed=Buffer.from(k[0].privateKey.export({format:'jwk'}).d,'base64url'); check(seed.length===32);
  const publicFiles={
   'pins.json':JSON.stringify({mode:'single-owner-v1',issuer:pub[0].toString('base64'),cold:pub[2].toString('base64')}),
   'release-public.pem':k[1].publicKey.export({format:'pem',type:'spki'}),
   'public-fingerprints.txt':pub.map((b,i)=>roles[i]+' '+c.createHash('sha256').update(b).digest('hex')).join('\n')
  };
  expected=[{'issuer.seed':seed.toString('base64'),'release-private.pem':pem(1),...publicFiles},{'recovery-private.pem':pem(2)}];
  seed.fill(0);
  for(const dir of [A,B]) names.forEach((n,i)=>write(dir,n,seal(pass,n,expected[i])));
  for(const [n,b] of Object.entries(publicFiles)) write(A,n,b);
 }
 names.forEach((n,i)=>{
  const a=open(pass,n,read(A,n)), b=open(pass,n,read(B,n));
  check(JSON.stringify(a)===JSON.stringify(b));
  if(expected) check(JSON.stringify(a)===JSON.stringify(expected[i]));
  if(!i) for(const f of ['pins.json','release-public.pem','public-fingerprints.txt']) check(read(A,f).toString()===a[f]);
 });
 console.log('KEYS_AND_BACKUP_VERIFIED');
}
if(require.main===module) run().catch(()=>{console.error('STOP - no verified result. Keep all files.');process.exitCode=1});
~~~

Успех подтверждает чтение, расшифровку и совпадение содержимого обеих пар архивов. Повторный запуск проверяет существующие архивы без замены. При STOP сохранить всё, не смешивать наборы и не создавать новые ключи поверх имеющихся. После успеха безопасно извлечь D и хранить отдельно. Сохранить публичные отпечатки отдельно для сверки.

## Восстановление и применение

Для восстановления на доверенном компьютере использовать проверенный блок выше из GitHub. Функция open принимает локально введённую фразу, исходное имя файла и байты любой копии. Формат — соль 16 байт, IV 12, тег 16, затем AES-256-GCM шифротекст gzip JSON. AAD — имя файла. Параметры scrypt указаны в derive. Разные соли и IV дают разные хеши архивов. Никогда не выводить возвращённый объект в консоль.

В локальной изолированной Linux x86_64 VM без общих папок, снимков и записи проверить SHA256 offline CLI и комплекта до работы с ключами. Раскрывать только active в закрытой временной файловой системе в памяти с каталогом 0700 и файлами 0600. issuer.seed используется для offline CLI issue, release-private.pem для ft_package.sh. Cold остаётся отдельным зашифрованным архивом вне доступа приложения. Не подключать его к VM установки. Завершив работу, убрать временные материалы.

Передавать только pins.json, сверенный release-public.pem, подписанный комплект и разрешения по [runbook](FT_CONTINUOUS_RUNBOOK.md). Сверять SHA256 сырых публичных ключей с отдельной записью.

