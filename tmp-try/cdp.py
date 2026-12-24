# Temporary. cdp.py <seconds> <expression> <program> [args]: the answer of a page, asked until it is not null.
import json, os, subprocess, sys, time, fcntl, signal
limit, code, command = float(sys.argv[1]), sys.argv[2], sys.argv[3:]
a, b = os.pipe(); c, d = os.pipe()
def before():
    r = fcntl.fcntl(a, fcntl.F_DUPFD, 20); w = fcntl.fcntl(d, fcntl.F_DUPFD, 20)
    os.dup2(r, 3); os.dup2(w, 4)
child = subprocess.Popen(command + ['--remote-debugging-pipe'], preexec_fn=before, close_fds=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
os.close(a); os.close(d); last = 0; buf = b''
def send(method, params={}, s=None):
    global last
    last += 1; m = {'id': last, 'method': method, 'params': params}
    if s: m['sessionId'] = s
    os.write(b, json.dumps(m).encode() + b'\0'); return last
def read():
    global buf
    while b'\0' not in buf:
        part = os.read(c, 65536)
        if not part: raise SystemExit('ended')
        buf += part
    m, buf = buf.split(b'\0', 1); return json.loads(m)
signal.alarm(int(limit) + 30)
send('Target.setDiscoverTargets', {'discover': True}); s = None; ask = None; end = time.time() + limit; got = 'nothing'
while time.time() < end:
    m = read()
    if m.get('method') == 'Target.targetCreated' and m['params']['targetInfo']['type'] == 'page' and not s: send('Target.attachToTarget', {'targetId': m['params']['targetInfo']['targetId'], 'flatten': True})
    if m.get('method') == 'Target.attachedToTarget' and not s:
        s = m['params']['sessionId']; time.sleep(4); start = time.time(); ask = send('Runtime.evaluate', {'expression': code, 'awaitPromise': True, 'returnByValue': True}, s)
    if ask and m.get('id') == ask:
        got = m.get('result', {}).get('result', {}).get('value', m); 
        if got is not None: print(f'after {time.time()-start:.0f} s:', got); break
        time.sleep(3); ask = send('Runtime.evaluate', {'expression': code, 'awaitPromise': True, 'returnByValue': True}, s)
else: print('at the end:', got)
if '--shot' in os.environ.get('MORE', ''): subprocess.run(['grim', os.environ['OUT'] + '/' + os.environ['NAME'] + '.png'])
send('Browser.close')
try: child.wait(10)
except Exception: child.kill()
