# Included only in the private copy of the continuous test after its first verified refresh.
# Reuse the existing client's in-memory session. No cookies or response data leave the namespace.
stage=53
import collections,concurrent.futures
pids=[p for p in pathlib.Path('/proc').glob('[0-9]*/comm') if p.exists() and p.read_text().strip()=='CORE_BIN']
need(len(pids)==1)
proc=pids[0].parent
def memory():
 fields={a.split(':')[0]:int(a.split()[1]) for a in (proc/'status').read_text().splitlines() if a.startswith(('VmRSS:', 'VmHWM:'))}
 return fields['VmRSS'],fields['VmHWM']
def request(path):
 h=connection() if path in ('/v2/runtime','/app/') else http.client.HTTPConnection(core.hostname,core.port,timeout=5)
 try:
  h.request('GET',path,headers={'Origin':private['origin']})
  response=h.getresponse()
  raw=response.read(2097152)
  return response.status if raw else 0
 except Exception:return 0
 finally:h.close()
def session_read():
 h=connection()
 try:
  h.request('POST','/v2/contracts/CR-02.session.read.v1',body,headers)
  response=h.getresponse()
  value=json.loads(response.read(65537))
  return response.status if same(value,session) else 0
 except Exception:return 0
 finally:h.close()
def rotate():
 global stage, transient
 stage=54
 current=json.loads(target.read_bytes())
 now=datetime.datetime.now(datetime.timezone.utc)
 need(stamp(current['authoritative_utc'])<=now<stamp(current['authoritative_until_utc']) and now<expiry)
 need(reg.read_bytes()==rb and json.loads(auth.read_bytes())==a)
 stage=55
 future=m.renew(current,now,expiry)
 tmp=backing/'next.json'
 write(tmp,json.dumps(future,separators=(',',':')).encode())
 tmp.replace(source)
 stage=56
 m.replace_context(source,target)
 stage=57
 need(target.read_bytes()==source.read_bytes())
 for attempt in range(6):
  status=ready_soak()
  if status==200:return
  need(status==503)
  transient+=1
  time.sleep(0.2)
 need(False)
def ready_soak():return request('/health/ready')
start=time.monotonic()
counts=collections.Counter()
failures=[0]*5
cycles=0
refreshes=0
transient=0
failed_stage=0
def report(seconds):
 rss,hwm=memory()
 row=dict(transient=transient,failed_stage=failed_stage,seconds=seconds,rss_kib=rss,hwm_kib=hwm,requests=sum(counts.values()),ok=counts[200],errors=sum(counts.values())-counts[200],sessions=(cycles+3)//4,refreshes=refreshes)
 row.update(dict(zip(['ready_errors','html_errors','runtime_errors','live_errors','session_errors'],failures)))
 with (module.parent/'load.jsonl').open('a') as stream:
  os.fchmod(stream.fileno(),0o644)
  print(json.dumps(row),file=stream,flush=True)
report(0)
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
 while time.monotonic()-start < 720:
  elapsed=time.monotonic()-start
  if not failed_stage and elapsed>=(refreshes+1)*120:
   try:
    rotate()
    refreshes+=1
   except Exception:
    failed_stage=stage
  batch=[pool.submit(request,path) for path in ['/health/ready','/app/','/v2/runtime','/health/live']]
  results=[f.result() for f in batch]
  if cycles%4==0:results.append(session_read())
  for index,status in enumerate(results):
   counts[status]+=1
   if status!=200:failures[index]+=1
  cycles+=1
  if cycles%20==0:report(int(time.monotonic()-start))
  time.sleep(max(0,min(0.25,0.25-(time.monotonic()-start-elapsed))))
report(int(time.monotonic()-start))
time.sleep(6)
stage=58
need(refreshes==5 and counts[200]==sum(counts.values()) and cycles>=900)
