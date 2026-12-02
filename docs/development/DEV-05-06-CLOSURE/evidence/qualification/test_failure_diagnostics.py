"""Offline safety tests: no product, Docker, network or CI execution."""
import importlib.util,json,os,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import collect_failure_diagnostics as helper
ROOT=Path(__file__).resolve().parents[5]
spec=importlib.util.spec_from_file_location('fixture_privacy',ROOT/'docs/development/DEV-06/evidence/privacy.py')
privacy=importlib.util.module_from_spec(spec);spec.loader.exec_module(privacy)
PATTERNS=privacy.fixture_patterns(ROOT/'docs/development/DEV-06/fixtures/secret_cases.json')
class Diagnostics(unittest.TestCase):
 def scenario(self,setup):
  with tempfile.TemporaryDirectory()as folder:
   base=Path(folder);source=base/'replay';source.mkdir();dest=base/'diagnostics';setup(source,base)
   result=helper.collect(source,dest,privacy,PATTERNS)
   files={p.relative_to(dest).as_posix():p.read_bytes()for p in dest.rglob('*')if p.is_file()}
   for data in files.values():privacy.inspect(data,PATTERNS)
   return result,files
 def test_fixed_chain_raw_bytes_and_scratch_exclusion(self):
  def setup(root,_):
   for relative in helper.STAGES:
    path=root/relative;path.mkdir(parents=True,exist_ok=True);(path/'RESULT.json').write_bytes(b'{"status":"CHANGES_REQUIRED"}\n');(path/'logs').mkdir();(path/'logs/tool.stderr.txt').write_bytes(b'actual compiler error\r\n')
    for name in ['source','target','checker','binaries','material']:
     p=path/name/'logs';p.mkdir(parents=True);(p/'bad.stdout.txt').write_bytes(b'DEV06_S5_PRIVATE_FORBIDDEN')
    (path/'logs/runner.py').write_bytes(b'NOT_A_LOG')
  r,f=self.scenario(setup);self.assertEqual(len(r['copied']),18);self.assertFalse(r['blocked']);self.assertEqual(r['qualification_status'],'NOT_QUALIFIED');self.assertEqual(f['diagnostics/legacy/'+'regression/'*7+'logs/tool.stderr.txt'],b'actual compiler error\r\n')
  self.assertFalse(any('/source/'in p or '/target/'in p for p in f))
 def test_guard_before_copy_or_hash_including_filename(self):
  def setup(root,_):
   (root/'logs').mkdir();(root/'RESULT.json').write_bytes(b'{}');(root/'logs/bad.stdout.txt').write_bytes(b'DEV06_S5_PRIVATE_FORBIDDEN');(root/'logs/DEV06_S5_PRIVATE_NAME.stderr.txt').write_bytes(b'safe')
  r,f=self.scenario(setup);self.assertEqual(len(r['copied']),1);self.assertEqual(len(r['blocked']),2);self.assertTrue(all('sha256'not in x for x in r['blocked']));self.assertFalse(any('PRIVATE'in p or 'bad.stdout'in p for p in f));self.assertEqual(r['status'],'PARTIAL_FAILURE_DIAGNOSTICS_ONLY')
 def test_symlink_fifo_binary_fail_closed(self):
  def setup(root,base):
   outside=base/'outside';outside.mkdir();(outside/'RESULT.json').write_bytes(b'outside');(root/'legacy').symlink_to(outside,target_is_directory=True);(root/'logs').mkdir();(root/'logs/link.stderr.txt').symlink_to(outside/'RESULT.json');(root/'logs/binary.stdout.txt').write_bytes(b'\x7fELF\0binary');os.mkfifo(root/'logs/fifo.stdout.txt');(root/'RESULT.json').write_bytes(b'{}')
  r,f=self.scenario(setup);self.assertEqual(len(r['copied']),1);self.assertGreaterEqual(len(r['blocked']),4);self.assertTrue(all(b'outside'not in d for d in f.values()))
 def test_bound_and_no_evidence_are_unavailable(self):
  def setup(root,_):(root/'RESULT.json').write_bytes(b'x'*17)
  with patch.object(helper,'MAX_FILE',16):r,_=self.scenario(setup)
  self.assertEqual(r['status'],'FAILURE_DIAGNOSTICS_UNAVAILABLE');self.assertEqual(len(r['blocked']),1)
 def test_success_or_nested_destination_denied(self):
  with tempfile.TemporaryDirectory()as folder:
   root=Path(folder)/'replay';root.mkdir()
   with self.assertRaises(AssertionError):helper.collect(root,root/'diag',privacy,PATTERNS)
   with self.assertRaises(AssertionError):helper.collect(root,Path(folder)/'diag',privacy,PATTERNS,'success')
if __name__=='__main__':unittest.main()
