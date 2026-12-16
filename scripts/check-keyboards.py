#!/usr/bin/env python3
"""Run after cargo build from the repository root, as the normal desktop user.

Private FIFOs simulate two keyboards, permission changes and reconnects.
Optional --blocked-device only inspects a real pending authorization; it never grants access.
"""
import argparse,subprocess,json,tempfile,os,time,struct
from pathlib import Path

def bus(*args):
 out=subprocess.check_output(['busctl','--user','--json=short','--',*args],text=True)
 return json.loads(out) if out.strip() else None
def wait_for(fn):
 for _ in range(160):
  value=fn()
  if value:return value
  time.sleep(.03)
 raise RuntimeError('timeout')
def registry():return bus('get-property','org.kde.StatusNotifierWatcher','/StatusNotifierWatcher','org.kde.StatusNotifierWatcher','RegisteredStatusNotifierItems')['data']
def windows():return json.loads(subprocess.check_output(['niri','msg','--json','windows'],text=True))
parser=argparse.ArgumentParser(description='Manual multi-keyboard regression in a niri session; never injects real input.')
parser.add_argument('--blocked-device',type=Path,help='Optional real unreadable keyboard, to check its per-device authorization entry without granting it access')
options=parser.parse_args()
with tempfile.TemporaryDirectory(prefix='whynome-keyboards-') as root:
 r=Path(root);(r/'config.toml').write_text('schema_version=1\nhold_ms=100\ntrigger="auto"\n')
 a,b=r/'keyboard-a',r/'keyboard-b';os.mkfifo(a);os.mkfifo(b)
 fa=os.open(a,os.O_RDWR|os.O_NONBLOCK);fb=os.open(b,os.O_RDWR|os.O_NONBLOCK);b.chmod(0)
 args=['target/debug/whynome','--config-dir',root,'watch','--device',str(a),'--device',str(b)]
 blocked=options.blocked_device
 if blocked:
  try:
   with blocked.open('rb',buffering=0):pass
  except PermissionError:pass
  else:raise RuntimeError('--blocked-device must be an existing unreadable keyboard')
  canonical=blocked.resolve()
  blocked_name=(Path('/sys/class/input')/canonical.name/'device/name').read_text().strip()
  args+=['--device',str(blocked)]
 log=open('/tmp/whynome-keyboards-test.log','w');p=subprocess.Popen(args,stdout=log,stderr=log)
 def owned():
  result=[]
  for w in windows():
   if w.get('app_id')!='io.whynome.WhyNoMe':continue
   try:
    if int(Path(f'/proc/{w["pid"]}/stat').read_text().split(')')[1].split()[1])==p.pid:result.append(w)
   except FileNotFoundError:pass
  return result
 def shown(prefix):return next((w for w in owned() if w.get('title')=='WhyNoMe · '+prefix),None)
 def event(fd,code,value):os.write(fd,struct.pack('llHHi',0,0,1,code,value))
 try:
  item=wait_for(lambda:next((x for x in registry() if str(p.pid) in x),None));name,obj=item.split('/',1);obj='/'+obj
  def title():return bus('get-property',name,obj,'org.kde.StatusNotifierItem','Title')['data']
  assert '已监听 1 个键盘' in title() and '待授权' in title(),title()
  if blocked:
   menu=bus('get-property',name,obj,'org.kde.StatusNotifierItem','Menu')['data']
   layout=bus('call',name,menu,'com.canonical.dbusmenu','GetLayout','iias','0','-1','0')
   serialized=json.dumps(layout,ensure_ascii=False)
   assert blocked_name in serialized and '点击授权' in serialized and '一次授权所有键盘' in serialized
  print('PASS: pending external keyboards and authorization remain visible while one keyboard is already listening',flush=True)
  b.chmod(0o600);wait_for(lambda:'已监听 2 个键盘' in title())
  print('PASS: newly readable second keyboard joined automatically without restarting',flush=True)
  event(fb,29,1);ctrl=wait_for(lambda:shown('Ctrl'));event(fa,42,1);combo=wait_for(lambda:shown('Ctrl+Shift'))
  assert ctrl['id']==combo['id'];print('PASS: second keyboard triggered Ctrl; modifiers from both keyboards updated the same window',flush=True)
  event(fb,29,0);wait_for(lambda:not owned());event(fa,42,0);time.sleep(.08)
  event(fb,125,1);wait_for(lambda:shown('Super'));os.close(fb);fb=None;b.unlink();wait_for(lambda:not owned())
  print('PASS: disconnecting a keyboard with Super held closed the panel',flush=True)
  os.mkfifo(b);fb=os.open(b,os.O_RDWR|os.O_NONBLOCK);wait_for(lambda:'已监听 2 个键盘' in title())
  event(fb,29,1);wait_for(lambda:shown('Ctrl'));event(fb,29,0);wait_for(lambda:not owned())
  print('PASS: reconnected second keyboard worked without stale held modifiers',flush=True)
 finally:
  if p.poll() is None:p.terminate();p.wait(timeout=5)
  os.close(fa)
  if fb is not None:os.close(fb)
  if b.exists():b.chmod(0o600)
  log.close()
