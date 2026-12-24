#!/usr/bin/python3 -I
"""Installs apps one after the other, starts each, looks whether it works, and takes a picture.

  run.py linux out org.videolan.VLC org.gimp.GIMP …      apps of Flathub
  run.py web out web-youtube=https://www.youtube.com/ …  web apps, in the Browser
  run.py windows out Notepad++.Notepad++ …               Windows programs from the list of winget

Runs as root in the container that setup.sh made. Writes out/results-….json and out/pictures.
A window can also show an error, so somebody has to look at the pictures: docs/app-tests.md.
"""
import datetime
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time
import urllib.request

GROUP = pathlib.Path('/sys/fs/cgroup/app')
# What an app may use on a computer with 2 GB, with some room in the compressed memory.
MEMORY = 2 * 1024**3
SWAP = 1024**3
ENV = {
    'HOME': '/home/tester',
    'USER': 'tester',
    'PATH': '/usr/local/bin:/usr/bin:/bin',
    'LANG': 'C.UTF-8',
    'XDG_RUNTIME_DIR': '/run/user/1000',
    'XDG_CURRENT_DESKTOP': 'labwc:wlroots',
    'XDG_SESSION_TYPE': 'wayland',
    'XDG_DATA_DIRS': '/home/tester/.local/share/flatpak/exports/share:/usr/local/share:/usr/share',
    'DBUS_SESSION_BUS_ADDRESS': 'unix:path=/run/user/1000/bus',
}
# These only ask something first, and the app itself comes after Return.
ASKS_FIRST = {'org.signal.Signal': 20, 'com.valvesoftware.Steam': 90}
# The tests of the bridge, which can install and start a Windows program. See windows_store.rs.
BRIDGE = '/usr/local/bin/bridge-tests'
USER = ['setpriv', '--reuid=1000', '--regid=1000', '--init-groups']


def ask(*command, seconds=60):
    """The words of a command that runs as the user, or None when it failed."""
    try:
        done = subprocess.run([*USER, *command], env=ENV, capture_output=True, text=True, timeout=seconds)
    except subprocess.TimeoutExpired:
        return None
    return done.stdout if done.returncode == 0 else None


def start(command, log, own_group=False):
    def join():
        os.setsid()
        if own_group:
            (GROUP / 'cgroup.procs').write_text(str(os.getpid()))

    return subprocess.Popen([*USER, *command], env=ENV, stdin=subprocess.DEVNULL, stdout=log, stderr=log, preexec_fn=join)


def desktop(out):
    log = open(out / 'desktop.log', 'w')
    start(['dbus-daemon', '--session', '--nofork', '--address=unix:path=/run/user/1000/bus'], log)
    time.sleep(1)
    ENV.update(WLR_BACKENDS='headless', WLR_RENDERER='pixman', WLR_LIBINPUT_NO_DEVICES='1')
    start(['labwc'], log)
    for _ in range(40):
        time.sleep(0.5)
        socket = [one.name for one in pathlib.Path('/run/user/1000').glob('wayland-*') if not one.name.endswith('.lock')]
        if socket:
            break
    else:
        sys.exit('labwc did not start')
    ENV['WAYLAND_DISPLAY'] = socket[0]
    ENV['DISPLAY'] = ':0'
    time.sleep(1)
    output = (ask('wlr-randr') or 'HEADLESS-1').split()[0]
    ask('wlr-randr', '--output', output, '--custom-mode', '1280x800')
    ask('dbus-update-activation-environment', 'WAYLAND_DISPLAY', 'DISPLAY', 'XDG_CURRENT_DESKTOP')
    for program in ('pipewire', 'wireplumber', 'pipewire-pulse'):
        start([program], log)


def windows():
    return [line for line in (ask('wlrctl', 'toplevel', 'list') or '').splitlines() if line.strip()]


def numbers(name):
    lines = (GROUP / name).read_text().split('\n')
    return {line.split()[0]: int(line.split()[1]) for line in lines if len(line.split()) == 2}


def used(log):
    """Memory that the programs of the app hold: their own, and the files that they have open as
    memory, such as their code. The group itself does not count code that was read before."""
    total = 0
    for number in (GROUP / 'cgroup.procs').read_text().split():
        try:
            sums = pathlib.Path(f'/proc/{number}/smaps_rollup').read_text()
            name = pathlib.Path(f'/proc/{number}/comm').read_text().strip()
        except OSError:
            continue
        held = sum(int(size) for size in re.findall(r'^(?:Pss|SwapPss): +(\d+) kB', sums, re.M)) * 1024
        total += held
        log.write(f'MEMORY {held / 1e6:.0f} MB {name}\n')
    return total


def new_group():
    end_group()
    GROUP.mkdir()
    (GROUP / 'memory.max').write_text(str(MEMORY))
    if (GROUP / 'memory.swap.max').exists():
        (GROUP / 'memory.swap.max').write_text(str(SWAP))


def end_group():
    if not GROUP.exists():
        return
    (GROUP / 'cgroup.kill').write_text('1')
    for _ in range(50):
        try:
            GROUP.rmdir()
            return
        except OSError:
            time.sleep(0.2)


def is_running():
    return 'populated 1' in (GROUP / 'cgroup.events').read_text()


def picture(place):
    """Takes the picture, and says whether something can be seen in it."""
    raw = place.with_suffix('.png')
    data = subprocess.run([*USER, 'grim', '-'], env=ENV, capture_output=True, timeout=30).stdout
    raw.write_bytes(data)
    subprocess.run(['convert', raw, '-resize', '960x', '-quality', '72', place], check=False)
    colors = subprocess.run(['convert', raw, '-resize', '320x', '-format', '%k', 'info:'], capture_output=True, text=True).stdout
    raw.unlink()
    return int(colors.strip() or 0) > 12


def watch(command, place, log, asks=0):
    """Starts something and answers what came of it. `asks` is how long to wait after a question."""
    new_group()
    before = set(windows())
    began = time.monotonic()
    with open(log, 'w') as words:
        child = start(command, words, own_group=True)
        shown = None
        while time.monotonic() - began < 150:
            time.sleep(0.5)
            child.poll()
            if set(windows()) - before:
                shown = time.monotonic() - began
                break
            if not is_running():
                break
        result = {}
        if shown is not None:
            result['seconds'] = round(shown, 1)
            time.sleep(25)
            if asks:
                # The window hears of the new keyboard a moment after it is there.
                ask('wtype', '-s', '1500', '-k', 'Return', '-s', '500')
                time.sleep(asks)
        # Many apps show a small window first, and then the real one.
        now = sorted(set(windows()) - before)
        sees = picture(place)
        result['windows'] = now[:5]
        words.flush()
        result['memory'] = round(used(words) / 1e6)
        words.flush()
        time.sleep(5)
        ended = not is_running() or not set(windows()) - before
        killed = numbers('memory.events').get('oom_kill', 0)
        end_group()
        child.wait()
    result['result'] = 'fails' if shown is None or ended or not sees or killed else 'works'
    if killed:
        result['why'] = 'memory'
    elif shown is None:
        result['why'] = 'window'
    elif ended:
        result['why'] = 'ended'
    elif not sees:
        result['why'] = 'empty'
    for _ in range(20):
        if not set(windows()) - before:
            break
        time.sleep(0.5)
    return result


def folder_size(path):
    done = subprocess.run(['du', '-sb', path], capture_output=True, text=True)
    return int(done.stdout.split()[0]) if done.stdout else 0


def linux(name, out):
    if not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_-]*(\.[A-Za-z0-9_][A-Za-z0-9_-]*){2,}', name):
        return None
    if shutil.disk_usage('/home').free < 12e9:
        ask('flatpak', 'uninstall', '--user', '-y', '--unused', seconds=300)
    log = out / 'logs' / f'{name}.txt'
    with open(log, 'w') as words:
        done = start(['flatpak', 'install', '--user', '-y', '--noninteractive', 'flathub', name], words)
        try:
            if done.wait(1500):
                return {'result': 'fails', 'why': 'install'}
        except subprocess.TimeoutExpired:
            done.kill()
            return {'result': 'fails', 'why': 'install'}
    about = ask('flatpak', 'info', '--user', name) or ''
    version = re.search(r'^\s*Version: (.+)$', about, re.M)
    place = (ask('flatpak', 'info', '--user', '--show-location', name) or '').strip()
    answer = {'version': version[1].strip()[:40] if version else '', 'disk': round(folder_size(place) / 1e6)}
    try:
        answer |= watch(['flatpak', 'run', '--user', name], out / 'pictures' / f'{name}.jpg', out / 'logs' / f'{name}.run.txt', ASKS_FIRST.get(name, 0))
    finally:
        ask('flatpak', 'kill', name)
        ask('flatpak', 'uninstall', '--user', '-y', '--delete-data', name, seconds=300)
    return answer


def web(word, out):
    name, _, address = word.partition('=')
    if not re.fullmatch(r'web-[a-z0-9-]+', name) or not address.startswith('https://'):
        return None
    profile = f'/home/tester/{name}'
    command = ['chromium', f'--app={address}', f'--user-data-dir={profile}', '--ozone-platform=wayland']
    command += ['--no-first-run', '--no-default-browser-check', '--remote-debugging-port=9222', '--password-store=basic']

    # The Browser tells which page is there: a page of its own means that the website did not come.
    seen = {}

    def look():
        try:
            pages = json.load(urllib.request.urlopen('http://127.0.0.1:9222/json', timeout=5))
            seen.update(next(page for page in pages if page['type'] == 'page'))
        except Exception as error:
            seen['error'] = str(error)

    import threading

    timer = threading.Timer(22, look)
    timer.start()
    answer = watch(command, out / 'pictures' / f'{name}.jpg', out / 'logs' / f'{name}.run.txt')
    timer.join()
    shutil.rmtree(profile, ignore_errors=True)
    answer['page'] = {key: seen.get(key, '')[:200] for key in ('url', 'title')}
    if answer['result'] == 'works' and not answer['page']['url'].startswith('https://'):
        answer |= {'result': 'fails', 'why': 'page'}
    return name, answer


def bridge(test, program, log, seconds):
    """Asks the bridge to do something, and reads the line in which it answers."""
    command = ['env', f'UOS_PROGRAM={program}', BRIDGE, f'windows_store::tests::{test}', '--ignored', '--exact', '--nocapture']
    text = ask(*command, seconds=seconds) or ''
    log.write_text(text)
    found = re.search(r'^ANSWER (.+)$', text, re.M)
    return json.loads(found[1]) if found else {'error': 'It took too long'}


def windows_program(name, out):
    logs = out / 'logs'
    # A server that is busy says nothing about the program.
    for wait in (90, 300, 0):
        done = bridge('really_gets', name, logs / f'{name}.txt', 1500)
        if not re.search('server is busy|no internet', done.get('error', '')):
            break
        time.sleep(wait)
    else:
        return None
    if 'error' in done:
        return f'winget-{name}', {'result': 'fails', 'why': 'install', 'said': done['error'][:200]}
    programs = done['answer']['programs']
    if not programs:
        return f'winget-{name}', {'result': 'fails', 'why': 'install', 'said': 'No program was found'}
    first = programs[0]['id']
    folder = pathlib.Path('/home/tester/.local/share/universal-os/windows') / first[4:].split('.')[0]
    source = folder / 'from.json'
    version = json.loads(source.read_text())['version'] if source.exists() else ''
    answer = {'version': version, 'disk': round(folder_size(folder) / 1e6), 'programs': [one['name'] for one in programs][:8]}
    # Some installers open their program at the end.
    ask('flatpak', 'kill', 'org.winehq.Wine')
    time.sleep(3)
    command = ['env', f'UOS_PROGRAM={first}', BRIDGE, 'windows_store::tests::really_starts', '--ignored', '--exact', '--nocapture']
    answer |= watch(command, out / 'pictures' / f'{name}.jpg', logs / f'{name}.run.txt')
    ask('flatpak', 'kill', 'org.winehq.Wine')
    shutil.rmtree(folder, ignore_errors=True)
    return f'winget-{name}', answer


def main():
    what, out, *names = sys.argv[1:]
    out = pathlib.Path(out)
    for folder in ('pictures', 'logs'):
        (out / folder).mkdir(parents=True, exist_ok=True)
    desktop(out)
    if what == 'linux':
        ask('flatpak', 'remote-add', '--user', '--if-not-exists', 'flathub', 'https://dl.flathub.org/repo/flathub.flatpakrepo')
    if what == 'windows':
        print('Wine:', bridge('really_gets', 'wine', out / 'logs' / 'wine.txt', 2400), flush=True)
    results = {}
    today = datetime.date.today().isoformat()
    for name in names:
        began = time.monotonic()
        try:
            answer = {'linux': linux, 'web': web, 'windows': windows_program}[what](name, out)
        except Exception as error:
            print(name, 'was not tested:', repr(error), flush=True)
            end_group()
            continue
        if not answer:
            continue
        key, answer = (f'linux-{name}', answer) if what == 'linux' else answer
        results[key] = {'date': today, **answer}
        print(key, json.dumps(results[key]), f'{time.monotonic() - began:.0f} s', flush=True)
        (out / f'results-{what}-{names[0].split("=")[0].replace("+", "p")}.json').write_text(json.dumps(results, indent=1))


main()
