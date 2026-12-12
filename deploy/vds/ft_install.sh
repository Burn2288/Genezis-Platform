#!/usr/bin/env bash
# Operator-authorized FT only. NEVER starts/enables services or creates authority.
set -euo pipefail
umask 077
[ "$(id -u)" -eq 0 ] || { echo FT_INSTALL_REQUIRES_ROOT >&2; exit 77; }
mode=install
if [ "${1:-}" = --refresh-context ]; then mode=refresh; shift; fi
export FT_INSTALL_MODE="$mode"
[ "$#" -eq 3 ] || { echo 'usage: ft_install.sh [--refresh-context] KIT_DIR EXTERNAL_OPERATOR_PUBLIC.pem PRIVATE_INPUTS_DIR' >&2; exit 64; }
export FT_KIT="$1" FT_OPERATOR_PUBLIC="$2" FT_INPUTS="$3"
python3 -I - <<'PY'
import os,pathlib,subprocess,hashlib,json,shutil,stat,datetime,pwd,grp,base64
try:
 continuous_value=os.environ.get('GENEZIS_FT_CONTINUOUS');assert continuous_value in [None,'0','1']
 continuous=continuous_value=='1'
 if continuous:assert os.environ.get('GENEZIS_FT_PROFILE')=='operator-v1'
 initial_mode=os.environ.get('GENEZIS_FT_INITIAL_MODE');assert initial_mode in [None,'single-owner-v1']
 kit=pathlib.Path(os.environ['FT_KIT']);pub=pathlib.Path(os.environ['FT_OPERATOR_PUBLIC']);inputs=pathlib.Path(os.environ['FT_INPUTS'])
 assert all(p.is_absolute() and p.resolve()==p for p in [kit,pub,inputs])
 assert not pub.is_relative_to(kit) and pub.is_file() and not pub.is_symlink()
 for p in [pub,*pub.parents]:
  assert p.lstat().st_uid==0 and p.lstat().st_mode&0o022==0 and not p.is_symlink()
 assert subprocess.run(['openssl','pkeyutl','-verify','-rawin','-pubin','-inkey',str(pub),'-in',str(kit/'KIT_SHA256SUMS'),'-sigfile',str(kit/'KIT_SIGNATURE')],capture_output=True).returncode==0
 pinned_public=pathlib.Path('/etc/genezis/ft-release-public.pem')
 continuous_marker=pathlib.Path('/etc/genezis/ft-continuous.enabled')
 if pinned_public.exists() or pinned_public.is_symlink():
  m=pinned_public.lstat();assert stat.S_ISREG(m.st_mode) and m.st_uid==0 and m.st_mode&0o7777==0o600 and m.st_nlink==1
  assert pinned_public.read_bytes()==pub.read_bytes()
 listed=set()
 for line in (kit/'KIT_SHA256SUMS').read_text().splitlines():
  digest,name=line.split('  ',1);p=pathlib.PurePosixPath(name);assert not p.is_absolute() and '..' not in p.parts
  listed.add(name)
  file=kit/name;assert file.is_file() and not file.is_symlink();assert hashlib.sha256(file.read_bytes()).hexdigest()==digest
 for p in kit.rglob('*'):assert not p.is_symlink() and (p.is_file() or p.is_dir())
 assert listed=={str(p.relative_to(kit)) for p in kit.rglob('*') if p.is_file()}-{'KIT_SHA256SUMS','KIT_SIGNATURE'}
 assert len(listed)==len((kit/'KIT_SHA256SUMS').read_text().splitlines())
 prov=json.loads((kit/'operator/provenance.json').read_text());auth=json.loads((kit/'operator/release-authorization.json').read_text());assert prov['profile']=='operator-v1' and prov['feature']=='ft-provisioning'
 assert __import__('re').fullmatch('[A-Za-z0-9_-]{1,128}',auth['release_id'])
 assert (auth.get('authorization_id')=='ft-operator-continuous-v1')==continuous, 'continuous_authorization_mode_mismatch'
 if os.environ['FT_INSTALL_MODE']=='refresh':
  root=pathlib.Path('/opt/genezis-platform/releases')/auth['release_id'];selected=root/'signed'
  for line in (kit/'KIT_SHA256SUMS').read_text().splitlines():
   digest,name=line.split('  ',1);assert hashlib.sha256((root/name).read_bytes()).hexdigest()==digest
  registry=pathlib.Path('/etc/genezis/release-trust/registry.json');context=pathlib.Path('/etc/genezis/release-verifier/context.json')
  assert registry.stat().st_uid==0 and registry.stat().st_mode&0o7777==0o600
  assert registry.read_bytes()==(root/'operator/release-trust.json').read_bytes()
  assert subprocess.run(['findmnt','-n','-o','OPTIONS','--target',str(registry)],capture_output=True).stdout.strip().split(b',').count(b'ro')==1
  st=selected.stat();now=datetime.datetime.now(datetime.timezone.utc);stamp=lambda t:t.isoformat(timespec='milliseconds').replace('+00:00','Z')
  c=dict(release_root=str(selected),release_root_dev=st.st_dev,release_root_ino=st.st_ino,registry_path=str(registry),registry_sha256=hashlib.sha256(registry.read_bytes()).hexdigest(),registry_version=1,deployment_id=auth['deployment_id'],release_id=auth['release_id'],channel=auth['channel'],source_commit=auth['source_commit'],source_tree=auth['source_tree'],from_schema=0,migrations=[dict(path='migrations/'+n,transactional=True) for n in ['1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql']],authoritative_utc=stamp(now-datetime.timedelta(seconds=1)),authoritative_until_utc=stamp(now+datetime.timedelta(seconds=299)))
  source=pathlib.Path('/var/lib/genezis-platform/config/ft-verifier-context.json');tmp=source.with_suffix('.new');tmp.write_text(json.dumps(c));tmp.chmod(0o600);tmp.replace(source)
  subprocess.run(['umount',str(context)],check=True,capture_output=True)
  subprocess.run(['mount','--bind',str(source),str(context)],check=True,capture_output=True);subprocess.run(['mount','-o','remount,bind,ro',str(context)],check=True,capture_output=True)
  print('FT_OPERATOR_CONTEXT_REFRESHED_REAL_OS_CLOCK');raise SystemExit(0)
 for p in [inputs,*inputs.parents]:assert p.lstat().st_uid==0 and p.lstat().st_mode&0o022==0 and not p.is_symlink()
 config=json.loads((inputs/'ft.pilot.json').read_text());assert config['environment']=='pilot' and config['deployment_id']==auth['deployment_id'];assert config['secrets_root']=='/var/lib/genezis-platform/secrets'
 # Required REAL operator inputs. No fake defaults, genesis DTO or OP grant seed.
 for name in ['ft.pilot.json','pg-ca.crt','recovery.json','recovery-trust.json','op-authority.json','ft.env']:
  p=inputs/name;assert p.is_file() and not p.is_symlink() and p.stat().st_uid==0 and p.stat().st_mode&0o077==0
 # Genuine offline signatures/OP/recovery must exist BEFORE install, not placeholders.
 assert 'GENEZIS_FT_INITIAL_MODE' not in (inputs/'ft.env').read_text() # Preparation/helper only, NEVER Core.
 initial=inputs/'initial-trust';assert initial.is_dir() and not initial.is_symlink() and initial.stat().st_uid==0 and initial.stat().st_mode&0o077==0
 trust_names=['permit.json','pins.json','issuer.sig','op-authority.json','recovery.json','recovery-trust.json']
 if initial_mode=='single-owner-v1':
  pins=json.loads((initial/'pins.json').read_bytes());assert set(pins)=={'mode','issuer','cold'} and pins['mode']==initial_mode
  der=subprocess.run(['openssl','pkey','-pubin','-in',str(pub),'-outform','DER'],check=True,capture_output=True).stdout
  assert len(der)==44 and der[:12].hex()=='302a300506032b6570032100'
  release_pin=base64.b64encode(der[12:]).decode();assert release_pin not in [pins['issuer'],pins['cold']]
  assert all(not (initial/n).exists() and not (initial/n).is_symlink() for n in ['requester.sig','authorizer.sig'])
 else:trust_names+=['requester.sig','authorizer.sig']
 for name in trust_names:
  p=initial/name;assert p.is_file() and not p.is_symlink() and p.stat().st_uid==0 and p.stat().st_mode&0o7777==0o600
 for name in ['op-authority.json','recovery.json','recovery-trust.json']:assert (inputs/name).read_bytes()==(initial/name).read_bytes()
 offline=kit/'operator/genezis-ft-initial-trust';assert offline.is_file() and not offline.is_symlink()
 assert hashlib.sha256(offline.read_bytes()).hexdigest()==prov['initial_trust_cli_sha256']
 # Do not weaken profile or print potentially private verification diagnostics.
 verify_env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LC_ALL']};verify_env['GENEZIS_FT_PROFILE']='operator-v1'
 if initial_mode=='single-owner-v1':verify_env['GENEZIS_FT_INITIAL_MODE']=initial_mode
 assert subprocess.run([str(offline),'verify','--dir',str(initial),'--config',str(inputs/'ft.pilot.json')],env=verify_env,capture_output=True,timeout=30).returncode==0
 secrets=inputs/'secrets';assert secrets.is_dir() and not secrets.is_symlink()
 for p in secrets.rglob('*'):
  assert not p.is_symlink();assert p.stat().st_mode&0o077==0 and p.stat().st_uid==0
 allow=secrets/'ft_allowlist';owner=secrets/'owner_telegram_user_id/1';assert allow.is_file() and owner.is_file()
 for p in [inputs,secrets,allow,owner]:assert p.stat().st_uid==0 and not p.is_symlink()
 ids=allow.read_text().splitlines();assert ids and all(v.isascii() and v.isdecimal() and not v.startswith('0') for v in ids);assert owner.read_text().strip() in ids
 root=pathlib.Path('/opt/genezis-platform/releases')/auth['release_id'];assert config['assets_dir']==str(root/'runtime/web') and config['migration_dir']==str(root/'signed/migrations');assert not root.exists()
 # Refuse an existing installation before changing any service or protected input.
 state=pathlib.Path('/var/lib/genezis-platform')
 assert not continuous_marker.exists() and not continuous_marker.is_symlink(), 'preserve_existing_continuous_selection'
 for p in [state/'secrets',state/'operator',pathlib.Path('/opt/genezis-platform/current'),pathlib.Path('/etc/genezis/release-trust/registry.json'),pathlib.Path('/etc/genezis/release-verifier/context.json')]:assert not p.exists() and not p.is_symlink()
 for name in ['ft.pilot.json','pg-ca.crt','recovery.json','recovery-trust.json','op-authority.json','ft-release-authorization.json']:assert not (state/'config'/name).exists() and not (state/'config'/name).is_symlink()
 assert not (state/'env/ft.env').exists() and not (state/'env/ft.env').is_symlink()
 for directory in [root.parent.parent,root.parent]:
  if not directory.exists():directory.mkdir(mode=0o755)
  assert directory.is_dir() and not directory.is_symlink() and directory.stat().st_uid==0 and directory.stat().st_mode&0o022==0 and directory.stat().st_mode&0o005==0o005
 unit_names=['genezis-ft.service','genezis-ft-restore.service','genezis-ft-context.service','genezis-ft-context.timer']
 for name in unit_names:assert 'deploy/vds/'+name in listed
 # Root must be able to traverse and execute the signed deployment entrypoints.
 for directory in [kit,kit/'deploy',kit/'deploy/vds']:
  m=directory.lstat();assert stat.S_ISDIR(m.st_mode) and not directory.is_symlink() and m.st_mode&0o100 and os.access(directory,os.X_OK)
 for name in ['deploy/vds/ft_install.sh','deploy/vds/ft_base.sh','deploy/vds/ft_restart.sh']:
  assert name in listed
  m=(kit/name).lstat();assert stat.S_ISREG(m.st_mode) and m.st_mode&0o100 and os.access(kit/name,os.X_OK)
 if continuous:
  assert 'deploy/vds/ft_context.py' in listed
  m=(kit/'deploy/vds/ft_context.py').lstat();assert stat.S_ISREG(m.st_mode) and os.access(kit/'deploy/vds/ft_context.py',os.R_OK)
 shutil.copytree(kit,root);root.chmod(0o755)
 # Fixed service identity; refuse collisions instead of changing existing users.
 try:assert pwd.getpwnam('genezis').pw_uid==10001 and pwd.getpwnam('genezis').pw_gid==10001
 except KeyError:
  try:pwd.getpwuid(10001);raise ValueError()
  except KeyError:pass
  try:assert grp.getgrnam('genezis').gr_gid==10001
  except KeyError:
   try:grp.getgrgid(10001);raise ValueError()
   except KeyError:pass
   subprocess.run(['groupadd','--gid','10001','genezis'],check=True,capture_output=True)
  subprocess.run(['useradd','--uid','10001','--gid','10001','--no-create-home','--shell','/usr/sbin/nologin','genezis'],check=True,capture_output=True)
 state=pathlib.Path('/var/lib/genezis-platform');(state/'config').mkdir(parents=True,exist_ok=True);(state/'env').mkdir(exist_ok=True)
 state.chmod(0o755);(state/'config').chmod(0o755);(state/'env').chmod(0o700)
 operator=state/'operator';assert not operator.exists();operator.mkdir(mode=0o700)
 for name in ['ft.pilot.json','pg-ca.crt']:shutil.copyfile(inputs/name,operator/name);(operator/name).chmod(0o600)
 installed_initial=operator/'initial-trust';installed_initial.mkdir(mode=0o700)
 for name in trust_names:
  shutil.copyfile(initial/name,installed_initial/name);(installed_initial/name).chmod(0o600)
 # Only the selected protected trust/state inputs are copied; NEVER signer private keys.
 shutil.copyfile(root/'operator/release-authorization.json',operator/'release-authorization.json');(operator/'release-authorization.json').chmod(0o600)
 assert not (state/'secrets').exists(), 'preserve_existing_secrets'
 shutil.copytree(secrets,state/'secrets')
 for p in [state/'secrets',*(state/'secrets').rglob('*')]:os.chown(p,10001,10001);p.chmod(0o700 if p.is_dir() else 0o600)
 for name in ['ft.pilot.json','pg-ca.crt','recovery.json','recovery-trust.json','op-authority.json']:
  dest=state/'config'/name;shutil.copyfile(inputs/name,dest);os.chown(dest,10001,10001);dest.chmod(0o600)
 shutil.copyfile(inputs/'ft.env',state/'env/ft.env');(state/'env/ft.env').chmod(0o600)
 dest=state/'config/ft-release-authorization.json';shutil.copyfile(root/'operator/release-authorization.json',dest);dest.chmod(0o600);os.chown(dest,10001,10001)
 (state/'byob').mkdir(mode=0o700,exist_ok=True);os.chown(state/'byob',10001,10001)
 # Install actual immutable verifier inputs for this FINAL physical release root.
 registry=pathlib.Path('/etc/genezis/release-trust/registry.json');context=pathlib.Path('/etc/genezis/release-verifier/context.json')
 for p in [registry,context]:
  p.parent.mkdir(parents=True,exist_ok=True);p.parent.chmod(0o755);p.parent.parent.chmod(0o755);assert not p.exists(), 'preserve_existing_verifier_inputs'
 shutil.copyfile(root/'operator/release-trust.json',registry);registry.chmod(0o600)
 selected=root/'signed';st=selected.stat();now=datetime.datetime.now(datetime.timezone.utc);stamp=lambda t:t.isoformat(timespec='milliseconds').replace('+00:00','Z')
 c=dict(release_root=str(selected),release_root_dev=st.st_dev,release_root_ino=st.st_ino,registry_path=str(registry),registry_sha256=hashlib.sha256(registry.read_bytes()).hexdigest(),registry_version=1,deployment_id=auth['deployment_id'],release_id=auth['release_id'],channel=auth['channel'],source_commit=auth['source_commit'],source_tree=auth['source_tree'],from_schema=0,migrations=[dict(path='migrations/'+n,transactional=True) for n in ['1_identity_session.sql','2_mfa.sql','3_identity_bootstrap.sql']],authoritative_utc=stamp(now-datetime.timedelta(seconds=1)),authoritative_until_utc=stamp(now+datetime.timedelta(seconds=299)))
 context.write_text(json.dumps(c));context.chmod(0o600)
 for p in [registry,context]:
  subprocess.run(['mount','--bind',str(p),str(p)],check=True,capture_output=True);subprocess.run(['mount','-o','remount,bind,ro',str(p)],check=True,capture_output=True)
 # Verify real bundle; never copy a binary under an old manifest.
 core_verify_env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LC_ALL']}
 core_verify_env['GENEZIS_FT_PROFILE']='operator-v1'
 if continuous:core_verify_env['GENEZIS_FT_CONTINUOUS']='1'
 # Initial single-owner mode is preparation/helper-only, never passed to Core.
 assert subprocess.run([str(root/'runtime/bin/genezis-core'),'artifact','verify','--manifest','release.json','--authorization',str(dest),'--release-trust',str(registry),'--release-root',str(root/'runtime')],env=core_verify_env,capture_output=True,timeout=30).returncode==0
 for name in ['op-authority.json','recovery.json','recovery-trust.json']:assert (state/'config'/name).read_bytes()==(installed_initial/name).read_bytes()
 assert subprocess.run([str(root/'operator/genezis-ft-initial-trust'),'verify','--dir',str(installed_initial),'--config',str(operator/'ft.pilot.json')],env=verify_env,capture_output=True,timeout=30).returncode==0
 # Persist the independently verified public pin; never embed a private signing key.
 pinned_public.parent.mkdir(mode=0o755,parents=True,exist_ok=True)
 for parent in [pinned_public.parent,*pinned_public.parent.parents]:
  m=parent.lstat();assert stat.S_ISDIR(m.st_mode) and m.st_uid==0 and m.st_mode&0o022==0
 if not pinned_public.exists():
  with pinned_public.open('xb') as out:
   os.fchmod(out.fileno(),0o600);os.fchown(out.fileno(),0,0);out.write(pub.read_bytes());out.flush();os.fsync(out.fileno())
 assert pinned_public.read_bytes()==pub.read_bytes()
 # Signed units are copied only; never daemon-reload/enable/start here.
 units=unit_names
 for name in units:
  assert 'deploy/vds/'+name in listed
  dest_unit=pathlib.Path('/etc/systemd/system')/name
  assert not dest_unit.exists() and not dest_unit.is_symlink(), 'preserve_existing_systemd_unit'
  shutil.copyfile(root/'deploy/vds'/name,dest_unit);dest_unit.chmod(0o644);os.chown(dest_unit,0,0)
 if continuous:
  with continuous_marker.open('xb') as out:
   os.fchmod(out.fileno(),0o600);out.write((auth['release_id']+'\n').encode());out.flush();os.fsync(out.fileno())

 current=pathlib.Path('/opt/genezis-platform/current');assert not current.exists() and not current.is_symlink(), 'preserve_existing_current';current.symlink_to(root)
 print('FT_FILES_INSTALLED_NOT_STARTED')
 print('FT_BASE_HELPER_RETAINED_OPERATOR_PROCEDURE_REQUIRED')
 print('FT_CONTINUOUS_UNITS_INSTALLED_NOT_STARTED' if continuous else 'FT_CONTEXT_VALID_LESS_THAN_300_SECONDS_OPERATOR_REPROVISION_REQUIRED')
except Exception:
 print('FT_OPERATOR_INSTALL_FAILED_CLOSED',file=__import__('sys').stderr);raise SystemExit(1)
PY
