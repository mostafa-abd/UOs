import json, os, socket, subprocess, sys, time
repo, out = sys.argv[1:3]
home, run = os.environ['HOME'], os.environ['XDG_RUNTIME_DIR']
sock = run + '/universal-os/player.sock'

class Player:
    def __init__(self, *files, extra=()):
        if os.path.exists(sock): os.remove(sock)
        self.log = open(f'{out}/mpv.txt', 'a')
        self.log.write(f'\n===== {files} {extra}\n'); self.log.flush()
        self.p = subprocess.Popen(['mpv', '--no-config', f'--include={repo}/player/player.conf', f'--osd-fonts-dir={repo}/player/fonts', f'--script={repo}/player',
            '--script=/usr/lib/mpv-mpris/mpris.so', '--vo=wlshm', '--ao=null', '--input-ipc-server=' + sock, *extra, '--', *files], stdout=self.log, stderr=self.log)
        for _ in range(50):
            time.sleep(.1)
            try:
                self.s = socket.socket(socket.AF_UNIX); self.s.connect(sock); break
            except OSError: pass
        self.f = self.s.makefile('r'); self.n = 0
    def do(self, *command):
        self.n += 1
        try:
            self.s.sendall((json.dumps({'command': list(command), 'request_id': self.n}) + '\n').encode())
            for line in self.f:
                answer = json.loads(line)
                if answer.get('request_id') == self.n: return answer.get('data')
        except OSError as error: return str(error)
    def get(self, name): return self.do('get_property', name)
    def run(self, name): return self.do('script-message-to', 'player', 'run', name)
    def move(self, x, y): self.do('mouse', int(x), int(y)); time.sleep(.25)
    def click(self, x, y, button='MBTN_LEFT'):
        self.move(x, y); self.do('keydown', button); time.sleep(.05); self.do('keyup', button); time.sleep(.35)
    def key(self, name): self.do('keypress', name); time.sleep(.15)
    def shot(self, name):
        subprocess.run(['grim', f'{out}/{name}.png']); print('shot', name, flush=True)
    def cost(self, seconds, name):
        def now(): return sum(map(int, open(f'/proc/{self.p.pid}/stat').read().rsplit(')', 1)[1].split()[11:13]))
        a, d = now(), (self.get('frame-drop-count') or 0) + (self.get('decoder-frame-drop-count') or 0)
        time.sleep(seconds)
        rollup = open(f'/proc/{self.p.pid}/smaps_rollup').read().split()
        print(f"{name}: {(now()-a)/seconds:.0f}% of a processor, dropped {(self.get('frame-drop-count') or 0) + (self.get('decoder-frame-drop-count') or 0) - d}, Pss {int(rollup[rollup.index('Pss:')+1])//1024} MB", flush=True)
    def end(self):
        self.do('quit'); time.sleep(.6)
        if self.p.poll() is None: self.p.kill(); print('had to be killed')

def part(run):
    try: run()
    except Exception as error: print('FAILED', repr(error), flush=True)
V, M = home + '/Videos/', home + '/Music/'
p = Player(); time.sleep(1.5); p.shot('01-home'); p.cost(3, 'home')
p.key('Ctrl+o'); time.sleep(.5); p.shot('02-open'); p.key('ESC')
p.key('Ctrl+u'); time.sleep(.5); p.shot('03-address'); p.key('ESC')
p.key('F1'); time.sleep(.5); p.shot('04-keys'); p.key('ESC')
p.key('Ctrl+,'); time.sleep(.5); p.shot('05-settings'); p.key('ESC'); p.end()
p = Player(V + 'The Long Way.mkv'); time.sleep(2); size = p.get('osd-dimensions'); print(size)
w, h = size['w'], size['h']
p.move(w/2, h/2); time.sleep(.4); p.shot('10-film')
p.move(w/2 + 60, h - 40); time.sleep(2.5); p.shot('11-peek')
p.move(w/2, h/2); p.cost(6, 'film with controls')
p.do('mouse', int(w/2), 100); time.sleep(3); p.shot('12-film-alone'); p.cost(8, 'film alone')
p.click(w/2, h/2, 'MBTN_RIGHT'); time.sleep(.3); p.shot('13-menu'); p.key('ESC')
for at, name in enumerate(['Ctrl+1', 'Ctrl+2', 'Ctrl+3', 'Ctrl+l', 'Ctrl+k', 'Ctrl+i']):
    p.key(name); time.sleep(.6); p.shot(f'2{at}-panel')
p.key('ESC')
p.key('v'); time.sleep(.4); p.shot('29-next-subtitles'); p.key('V')
p.key('m'); time.sleep(.3); p.shot('30-toast'); p.key('m')
p.do('script-message-to', 'player', 'volume', '180'); time.sleep(.5); print('af', p.get('af'))
p.key('e'); time.sleep(.5); print('af', p.get('af')); p.key('e')
p.key('i'); time.sleep(1.5); p.shot('31-mini'); p.move(100, 60); time.sleep(.4); p.shot('32-mini-controls'); p.key('i'); time.sleep(1); p.shot('33-back')
p.key('f'); time.sleep(1); p.move(300, 300); time.sleep(.4); p.shot('34-full'); p.key('ESC'); time.sleep(1)
p.key('s'); time.sleep(1); p.shot('35-saved')
p.key('Ctrl+e'); time.sleep(2); p.key('Ctrl+e'); time.sleep(1.5); p.shot('36-part')
print('user-data', json.dumps(p.get('user-data/player')))
p.end()
p = Player(); p.do('script-message-to', 'player', 'open', json.dumps({'paths': [V + 'Series/Part 2.mp4'], 'window': True})); time.sleep(2); print('list', [i['filename'] for i in p.get('playlist')], p.get('playlist-pos')); p.end()
p = Player(V + 'The Long Way.mkv'); time.sleep(2); p.shot('40-going-on'); print('from', p.get('time-pos')); p.end()
p = Player(M + 'Album/01 Morning.mp3'); time.sleep(6); p.shot('50-song'); p.cost(5, 'song with bars')
p.key('Ctrl+2'); time.sleep(.6); p.shot('51-song-panel'); p.key('ESC')
p.key('q'); time.sleep(1.5); p.shot('52-closed'); print('after close', p.get('pause'), p.get('time-pos'), p.get('current-ao'), p.get('audio-params'), p.get('lavfi-complex'), p.get('vo-configured')); p.cost(5, 'song without window')
p.do('script-message-to', 'player', 'show'); time.sleep(2.5); p.shot('53-again'); print('again', p.get('time-pos')); p.end()
p = Player(M + 'Plain/Evening.mp3'); time.sleep(3); p.shot('54-plain')
p.do('script-message-to', 'player', 'open', json.dumps({'paths': [V + 'Series/Part 2.mp4'], 'window': True})); time.sleep(2); p.shot('55-film-after-song')
p.do('script-message-to', 'player', 'open', json.dumps({'paths': [M + 'Album/01 Morning.mp3', M + 'Album/02 Noon.mp3'], 'at': 2, 'window': False})); time.sleep(2); p.shot('56-song-in-back'); print('song after film', p.get('path'), p.get('vo-configured'), p.get('aid'), p.get('current-ao')); p.cost(5, 'song in the back'); p.end()
p = Player(V + 'hdr.mkv'); time.sleep(3); p.shot('60-hdr'); print('vf', p.get('vf')); p.end()

# As slow as an old computer: the compositor and the player together get only a part of one processor.
G = '/sys/fs/cgroup/'
def limit(percent):
    os.makedirs(G + 'slow', exist_ok=True)
    open(G + 'slow/cpu.max', 'w').write(f'{percent * 1000} 100000')
def into(pid): open(G + 'slow/cgroup.procs', 'w').write(str(pid))
def slow():
    os.makedirs(G + 'all', exist_ok=True)
    for pid in open(G + 'cgroup.procs').read().split():
        try: open(G + 'all/cgroup.procs', 'w').write(pid)
        except OSError: pass
    open(G + 'cgroup.subtree_control', 'w').write('+cpu')
    limit(100); into(subprocess.check_output(['pidof', 'labwc']).decode().strip())
    for name in ['perf.mp4']:
        for full in [False, True]:
            for percent in [100, 30, 22, 16]:
                limit(percent)
                p = Player(V + name); into(p.p.pid); time.sleep(3)
                if full: p.key('f'); time.sleep(1.5)
                print('limit', percent, 'full' if full else 'window', end=' '); p.cost(8, name); p.end()
part(slow)
print(open('/proc/cpuinfo').read().split('model name')[1].split('\n')[0])
