"""Targeted real environment probe; never full product qualification."""
import argparse,json
from pathlib import Path
from environment import Environment
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);a=p.parse_args();env=Environment(a.output);result={'status':'NOT_RUN','scope':'real PG16.8 environment only; no product API coverage','application_ready':False}
try:
 env.start();result['status']='REAL_PG16_8_ENVIRONMENT_AVAILABLE_NOT_PRODUCT_QUALIFICATION'
except Exception as error:
 result.update(status='BLOCKED_ENVIRONMENT',failure_class=type(error).__name__)
 raise
finally:
 env.cleanup();env.guard.persist(a.output/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
print(json.dumps(result))
