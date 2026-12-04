"""Explicit nested metadata launcher; original DEV08 runner and semantics unchanged."""
import sys;sys.dont_write_bytecode=True
import argparse,json
from pathlib import Path
from dev10_source import scope
from dev10_dev09_adapter import load
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['run'])
 for n in ('repo','binding','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 assert a.qualification_authorized
 repo=a.repo.resolve();b=json.loads(a.binding.read_bytes());proof=scope(repo,b['source'])
 modules,receipt=load(repo,b['source'],proof['reviewed_delta'])
 old,old_receipt=modules['dev09_dev08_adapter'].load(repo,b['source'])
 raise SystemExit(old['dev08_run'].main(repo,a.binding,a.output))
