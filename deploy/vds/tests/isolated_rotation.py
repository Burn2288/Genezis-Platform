"""Synthetic files only. Run from a disposable Linux test environment:
systemd-run --wait --pipe --collect -p CPUQuota=25% -p MemoryMax=256M -p PrivateTmp=yes -p RuntimeMaxSec=55s unshare --mount --propagation private python3 -I -B /absolute/path/to/isolated_rotation.py
"""
import os,sys,pathlib,tempfile,subprocess,importlib.util
P=pathlib.Path
if os.geteuid()!=0 or os.readlink('/proc/self/ns/mnt')==os.readlink('/proc/1/ns/mnt'):
 raise SystemExit('Requires isolated root mount namespace')
if any('shared:' in row for row in P('/proc/self/mountinfo').read_text().splitlines() if row.split()[4] in ('/','/tmp')):
 raise SystemExit('Private mount propagation required')
spec=importlib.util.spec_from_file_location("ft",P(__file__).resolve().parents[1]/'ft_context.py')
ft=importlib.util.module_from_spec(spec)
spec.loader.exec_module(ft)
def run(*args):
 subprocess.run(args,check=True)
with tempfile.TemporaryDirectory() as d:
 root=P(d)
 dst=root/'context.json'
 slots=[root/'slot0',root/'slot1']
 for i,path in enumerate([dst,*slots]):
  path.write_text(str(i))
  path.chmod(0o600)
 run('mount','--bind',root,root)
 run('mount','--make-private',root)
 try:
  ft.attach_slot(slots[0],dst,())
  proc=subprocess.Popen(['unshare','--mount','--propagation','private','sh','-ec','mount --make-rshared "$1"; echo ok; exec sleep 45','test',str(root)],stdout=subprocess.PIPE)
  try:
   assert proc.stdout.readline()==b'ok\n'
   ns=['nsenter','--mount=/proc/'+str(proc.pid)+'/ns/mnt','--']
   for prefix in [[],ns]:
    assert ft.call([*prefix,'python3','-I','-B','-S','-c',ft._UNDERLAY,str(root)])==b'0'
   for i in range(6):
    ft.rotate_views(slots[i%2],slots[1-i%2],dst,ns)
    assert ft.call([*ns,'cat',str(dst)])==dst.read_bytes()==slots[1-i%2].read_bytes()
    ft.ro(dst,ns)
    ft.ro(dst)
   print('ROTATIONS=6/6 UNDERLAY=2/2')
  finally:
   proc.terminate()
   proc.wait()
 finally:
  if ft.context_mount(dst): run('umount',dst)
  run('umount',root)
