# Temporary. Starts a browser like the bridge does, and measures.
import json, os, subprocess, sys, time, shutil, base64
name, program = sys.argv[1:3]
out = os.environ['OUT']
data = os.path.expanduser('~/.config/uos-shell-' + name)
page = 'file://' + os.environ['REPO'] + '/tmp-try/page.html?graphics=software'
a, b = os.pipe(); c, d = os.pipe()
def before():
    x, y = os.dup(a), os.dup(d)
    x2, y2 = os.dup(x), os.dup(y)
    import fcntl
    r = fcntl.fcntl(x, fcntl.F_DUPFD, 20); w = fcntl.fcntl(y, fcntl.F_DUPFD, 20)
    os.dup2(r, 3); os.dup2(w, 4)
flags = '''--disable-gpu --ozone-platform=wayland --kiosk --enable-features=NetworkServiceInProcess2
--autoplay-policy=no-user-gesture-required --force-dark-mode --disable-hang-monitor --no-first-run --no-default-browser-check
--disable-background-networking --disable-component-update --disable-domain-reliability --disable-breakpad --disable-extensions
--disable-pinch --hide-crash-restore-bubble --password-store=basic --remote-debugging-pipe'''.split()
start = time.time()
log = open(f'{out}/kiosk-{name}.log', 'w')
child = subprocess.Popen([program, f'--user-data-dir={data}', *flags, '--app=data:text/html,<title>Universal OS</title><body style=background:black>'],
    preexec_fn=before, close_fds=False, stdout=log, stderr=log)
os.close(a); os.close(d)
last = 0; session = None
def send(method, params={}, s=None):
    global last
    last += 1
    m = {'id': last, 'method': method, 'params': params}
    if s: m['sessionId'] = s
    os.write(b, json.dumps(m).encode() + b'\0'); return last
buf = b''
def read():
    global buf
    while b'\0' not in buf:
        part = os.read(c, 65536)
        if not part: raise SystemExit('ended')
        buf += part
    m, buf = buf.split(b'\0', 1)
    return json.loads(m)
send('Browser.getVersion'); send('Target.setDiscoverTargets', {'discover': True})
import signal; signal.alarm(60)
loaded = None; shot = None
while True:
    m = read()
    if 'result' in m and 'product' in m['result']: print(m['result']['product'], m['result']['userAgent'], f'{time.time()-start:.2f} s to answer')
    if m.get('method') == 'Target.targetCreated':
        t = m['params']['targetInfo']
        if t['type'] == 'page': print('target', t['url'][:60])
        if t['type'] == 'page' and t['url'].startswith('data:') and not session:
            send('Target.attachToTarget', {'targetId': t['targetId'], 'flatten': True})
    if m.get('method') == 'Target.attachedToTarget' and not session:
        session = m['params']['sessionId']
        send('Page.enable', s=session); send('Runtime.enable', s=session)
        send('Runtime.addBinding', {'name': 'uosSend'}, session)
        send('Page.navigate', {'url': page}, session)
    if m.get('method') == 'Runtime.exceptionThrown': print('EXCEPTION', json.dumps(m)[:300])
    if m.get('method') == 'Page.loadEventFired' and not loaded:
        loaded = time.time() - start; print(f'{loaded:.2f} s to the page')
        time.sleep(6)
        shot = send('Runtime.evaluate', {'expression': 'JSON.stringify([innerWidth,innerHeight,document.querySelectorAll("*").length,CSS.supports("backdrop-filter","blur(2px)")])'}, session)
    if shot and m.get('id') == shot:
        print(m['result']['result'].get('value')); break
time.sleep(2)
all_ = {}
parents = {}
for p in os.listdir('/proc'):
    if p.isdigit():
        try: parents[int(p)] = int(open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split()[1])
        except OSError: pass
mine = {child.pid}
for _ in range(8): mine |= {p for p, q in parents.items() if q in mine}
total = priv = 0; rows = []
for p in mine:
    try:
        r = dict((l.split(':')[0], int(l.split()[1])) for l in open(f'/proc/{p}/smaps_rollup').read().splitlines()[1:])
        line = open(f'/proc/{p}/cmdline').read().replace('\0', ' ')
    except OSError: continue
    kind = next((w for w in line.split() if w.startswith('--type=') or w.startswith('--utility-sub-type')), 'main')
    kind = ' '.join(w for w in line.split() if w.startswith('--type=') or w.startswith('--utility-sub-type')) or 'main'
    total += r['Pss']; own = r['Private_Clean'] + r['Private_Dirty']; priv += own; rows.append((r['Pss']//1024, own//1024, kind))
print(f'{total//1024} MB PSS, {priv//1024} MB private, {len(rows)} processes')
for r in sorted(rows, reverse=True): print('   ', *r)
subprocess.run(['grim', f'{out}/kiosk-{name}.png']); print(subprocess.run(['wlrctl', 'toplevel', 'list'], capture_output=True, text=True).stdout.strip())
send('Browser.close')
try: child.wait(10)
except Exception: child.kill()
time.sleep(1)
