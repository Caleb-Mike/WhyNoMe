#!/usr/bin/env python3
"""Manual niri/Wayland regression: 1.5s gating, invisible preparation, same-surface updates and dismissal.

Run from the repository root after cargo build. Uses a private FIFO, never injects real input.
"""
import json,os,struct,subprocess,tempfile,time
from pathlib import Path

def windows():return json.loads(subprocess.check_output(['niri','msg','--json','windows'],text=True))
def wait_for(fn):
 for _ in range(130):
  value=fn()
  if value:return value
  time.sleep(.025)
 raise RuntimeError('timeout')
with tempfile.TemporaryDirectory(prefix='whynome-live-') as root:
 r=Path(root);(r/'config.toml').write_text('schema_version=1\nhold_ms=1500\ntrigger="auto"\n');(r/'shortcuts').mkdir()
 doc='schema_version=1\n'
 for id,key,action in [('ctrl','Ctrl+C','复制'),('super','Super+T','打开终端'),('combo','Ctrl+Shift+V','粘贴')]:
  doc+=f'[[shortcuts]]\nid="test.{id}"\nscope="desktop"\nkeys=["{key}"]\naction="{action}"\nsource="test"\n'
 (r/'shortcuts/test.toml').write_text(doc)
 fifo=r/'input';os.mkfifo(fifo);fd=os.open(fifo,os.O_RDWR|os.O_NONBLOCK)
 log=open('/tmp/whynome-live-test.log','w');p=subprocess.Popen(['target/debug/whynome','--config-dir',root,'watch','--device',str(fifo)],stdout=log,stderr=log)
 def own():
  result=[]
  for w in windows():
   if w.get('app_id')!='io.whynome.WhyNoMe':continue
   try:
    if int(Path(f'/proc/{w["pid"]}/stat').read_text().split(')')[1].split()[1])==p.pid:result.append(w)
   except FileNotFoundError:pass
  return result
 def shown(prefix):return next((w for w in own() if w.get('title')=='WhyNoMe · '+prefix),None)
 def event(code,value):os.write(fd,struct.pack('llHHi',0,0,1,code,value))
 try:
  time.sleep(.2);t=time.monotonic();event(29,1);time.sleep(1.35);assert not shown('Ctrl'),'popup appeared before 1.5 seconds'
  ctrl=wait_for(lambda:shown('Ctrl'));elapsed=time.monotonic()-t
  assert elapsed>=1.5 and elapsed<2.5,elapsed
  print('PASS: threshold 1.5s; first visible-ready window after %.3fs with size %s'%(elapsed,ctrl['layout']['window_size']),flush=True)
  assert ctrl['layout']['window_size'][1]<500 and not ctrl['is_focused']
  first_id=ctrl['id'];first_pid=ctrl['pid'];event(42,1)
  states=[]
  def updated():
   current=own();states.append([(w['id'],w['pid'],w.get('title')) for w in current])
   return next((w for w in current if w.get('title')=='WhyNoMe · Ctrl+Shift'),None)
  combo=wait_for(updated)
  assert combo['id']==first_id and combo['pid']==first_pid
  assert all(state and all(w[0]==first_id and w[1]==first_pid for w in state) for state in states),states
  time.sleep(.35);combo=shown('Ctrl+Shift');assert combo['id']==first_id
  subprocess.run(['niri','msg','action','screenshot-window','--id',str(first_id),'--path','/tmp/whynome-live-combo.png'],check=True,stdout=subprocess.DEVNULL)
  print('PASS: Ctrl -> Ctrl+Shift updated header and filtered rows in the same window/process without closing',flush=True)
  event(56,1);alt=wait_for(lambda:shown('Ctrl+Alt+Shift'));assert alt['id']==first_id
  print('PASS: adding Alt reused the same surface',flush=True)
  event(46,1);wait_for(lambda:not own());print('PASS: executing a shortcut still immediately closed the panel',flush=True)
  event(46,0);event(56,0);event(42,0);event(29,0)
  time.sleep(.08);event(29,1);time.sleep(1.2)
  assert not shown('Ctrl')
  preparing=own()
  if preparing:
   subprocess.run(['niri','msg','action','screenshot-window','--id',str(preparing[0]['id']),'--path','/tmp/whynome-preparing.png'],check=True,stdout=subprocess.DEVNULL)
  event(29,0);wait_for(lambda:not own());time.sleep(.5);assert not own()
  print('PASS: releasing during invisible preparation canceled it without a delayed popup',flush=True)
  event(125,1);visible=wait_for(lambda:shown('Super'));event(125,0);wait_for(lambda:not own())
  print('PASS: releasing a visible Super hint closed its surface',flush=True)


 finally:
  p.terminate();p.wait(timeout=5);os.close(fd);log.close()
