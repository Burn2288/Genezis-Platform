"""Bounded opaque TLS relay in the existing PG network namespace; never a TLS terminator.
Control is a private run-owned file: {epoch: positive integer, mode: pass|hold|drop|stop}.
Arm hold only AFTER an independent PG observer sees COMMIT waiting at the deferred
fixture advisory-lock barrier; release DB barrier, observe durable commit, then drop.
No SQL/request/password/packet contents are persisted or inspected.
"""
import argparse,asyncio,json,os,time
from pathlib import Path
async def serve(control,report,seconds):
 assert 0<seconds<=90 and control.parent.is_dir()and not control.is_symlink()
 start=time.monotonic();gate=asyncio.Event();gate.set();pairs=[];tasks=set();state=dict(kind='OPAQUE_TLS_COMMIT_ACK_RELAY',listen_port=6543,upstream_port=5432,mode='pass',control_epoch=0,accepted=0,rejected=0,client_bytes=0,server_bytes=0,forwarded_server_bytes=0,held_bytes=0,closed_pairs=0,packet_buffers_persisted=False,status='STARTING')
 def publish():
  state['elapsed_seconds']=round(time.monotonic()-start,6);tmp=report.with_suffix('.tmp');tmp.write_text(json.dumps(state,sort_keys=True)+'\n');os.replace(tmp,report)
 def close_pairs():
  for client,server in pairs:client.close();server.close()
 async def relay(reader,writer,downstream):
  while True:
   data=await reader.read(65536)
   if not data:break
   field='server_bytes'if downstream else'client_bytes';state[field]+=len(data)
   if state['client_bytes']+state['server_bytes']>4*1024*1024:raise RuntimeError('BYTE_BUDGET')
   if downstream:
    if not gate.is_set():state['held_bytes']+=len(data);publish()
    await gate.wait()
    if state['mode']in('drop','stop'):break
   writer.write(data);await writer.drain()
   if downstream:state['forwarded_server_bytes']+=len(data)
 async def connection(reader,writer):
  if state['accepted']>=1:state['rejected']+=1;writer.close();return
  state['accepted']+=1;up=None
  try:
   ur,up=await asyncio.open_connection('127.0.0.1',5432);pairs.append((writer,up));state['status']='CONNECTED';publish()
   both=[asyncio.create_task(relay(reader,up,False)),asyncio.create_task(relay(ur,writer,True))];tasks.update(both)
   done,pending=await asyncio.wait(both,return_when=asyncio.FIRST_COMPLETED)
   for task in pending:task.cancel()
   await asyncio.gather(*both,return_exceptions=True)
  except Exception:state['relay_failure']='CONNECTION_CLOSED_OR_BUDGET'
  finally:
   writer.close()
   if up is not None:up.close()
   state['closed_pairs']+=1;publish()
 server=await asyncio.start_server(connection,'0.0.0.0',6543,limit=65536);state['status']='LISTENING';publish()
 try:
  async with server:
   while time.monotonic()-start<seconds:
    if control.exists():
     assert not control.is_symlink()and control.stat().st_size<=256
     command=json.loads(control.read_bytes());assert set(command)=={'epoch','mode'}and type(command['epoch'])is int and command['epoch']>0 and command['mode']in('pass','hold','drop','stop')
     if command['epoch']>state['control_epoch']:
      state.update(control_epoch=command['epoch'],mode=command['mode'])
      if command['mode']=='hold':gate.clear()
      else:gate.set()
      if command['mode']in('drop','stop'):close_pairs()
      publish()
      if command['mode']=='stop':break
    await asyncio.sleep(.01)
 finally:
  server.close();await server.wait_closed();state['mode']='stop';gate.set();close_pairs()
  for task in tasks:
   if not task.done():task.cancel()
  await asyncio.gather(*tasks,return_exceptions=True);state['status']='STOPPED';publish()
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--control',type=Path,required=True);p.add_argument('--report',type=Path,required=True);p.add_argument('--seconds',type=int,default=60);a=p.parse_args();asyncio.run(serve(a.control,a.report,a.seconds))
