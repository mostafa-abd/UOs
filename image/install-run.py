"""Temporary: installs an image on an encrypted virtual disk, starts it from there and uses it."""
import importlib.util
import os
import shutil
import subprocess
import sys
import time

from PIL import Image, ImageOps

source = open('image/test-screens.py', encoding='utf-8').read()
assert source.endswith('\nmain()\n')
os.makedirs('/tmp/lab', exist_ok=True)
open('/tmp/lab/screens.py', 'w', encoding='utf-8').write(source[: -len('main()\n')])
spec = importlib.util.spec_from_file_location('screens', '/tmp/lab/screens.py')
screens = importlib.util.module_from_spec(spec)
spec.loader.exec_module(screens)

iso, folder = sys.argv[1], os.path.abspath(sys.argv[2])
os.makedirs(folder, exist_ok=True)
PASSWORD = 'a test password'
VARS = '/tmp/lab/vars.fd'
started = time.time()
STAGE = os.environ.get('STAGE', 'vlc')
MEMORY = os.environ.get('MEMORY', '2048')


def say(text):
    print(f'{time.time() - started:5.0f} s  {text}', flush=True)


class Computer(screens.Computer):
    """Keeps what the firmware wrote, and can start without the medium."""

    def __init__(self, medium=True):
        super().__init__(iso, folder)
        if os.path.exists(VARS):
            shutil.copy(VARS, f'{self.work}/vars.fd')
        self.options[self.options.index('-m') + 1] = MEMORY
        if not medium:
            at = next(i for i, part in enumerate(self.options) if 'media=cdrom' in part)
            del self.options[at - 1 : at + 3]
        self.options = [o.replace(f'file:{folder}/serial.txt', f'file:{folder}/serial-{"live" if medium else "disk"}.txt') for o in self.options]
        if os.environ.get('FIRMWARE') == 'bios':
            while any('if=pflash' in part for part in self.options):
                at = next(i for i, part in enumerate(self.options) if 'if=pflash' in part)
                del self.options[at - 1 : at + 1]
        at = self.options.index('hda-duplex')
        self.options[at - 1 : at + 1] = ['-audiodev', 'none,id=a', '-device', 'hda-duplex,audiodev=a']

    def __exit__(self, *_):
        self.process.terminate()
        self.process.wait(60)
        shutil.copy(f'{self.work}/vars.fd', VARS)
        shutil.rmtree(self.work)

    def color(self, x, y):
        self.shot('now')
        return Image.open(f'{folder}/now.png').convert('RGB').getpixel((x, y))

    def bright(self):
        self.shot('now')
        return not screens.is_dark(f'{folder}/now.png')

    def do(self, *steps):
        for step in steps:
            self.step(step)


def until(what, check, seconds, every=2):
    end = time.time() + seconds
    while time.time() < end:
        if check():
            say(what)
            return True
        time.sleep(every)
    say(f'NOT: {what}')
    return False


def is_red(pixel):
    return pixel[0] > 180 and pixel[1] < 110 and pixel[2] < 110


def is_blue(pixel):
    return pixel[2] > 200 and pixel[0] < 60


def words(computer, box=(480, 180, 1120, 820)):
    """What a person reads in the middle of the screen."""
    computer.shot('now')
    part = ImageOps.invert(Image.open(f'{folder}/now.png').convert('L').crop(box))
    part.resize((part.width * 2, part.height * 2), Image.LANCZOS).save('/tmp/lab/words.png')
    return ' '.join(subprocess.run(['tesseract', '/tmp/lab/words.png', '-', '--psm', '6'], capture_output=True, text=True).stdout.split())


def blue_button(computer, box=(480, 180, 1120, 820)):
    """The middle of the lowest blue button in the box."""
    computer.shot('now')
    picture = Image.open(f'{folder}/now.png').convert('RGB')
    rows = []
    for y in range(box[1], box[3], 2):
        xs = [x for x in range(box[0], box[2], 2) if is_blue(picture.getpixel((x, y)))]
        if len(xs) > 20:
            rows.append((y, xs))
    if not rows:
        return None
    last = [row for row in rows if rows[-1][0] - row[0] < 40]
    y, xs = last[len(last) // 2]
    return (min(xs) + max(xs)) // 2, y


def press_blue(computer, what):
    at = blue_button(computer)
    say(f'{what}: {at}')
    if at:
        computer.click(*at)
        time.sleep(2)
    return bool(at)


def read_group(picture, box):
    """The last group of the key, as a person would read it from the screen."""
    part = ImageOps.invert(Image.open(picture).convert('L').crop(box))
    found = []
    for size in (4, 6, 3):
        part.resize((part.width * size, part.height * size), Image.LANCZOS).save('/tmp/lab/group.png')
        text = subprocess.run(['tesseract', '/tmp/lab/group.png', '-', '--psm', '7', '-c', 'tessedit_char_whitelist=BCDEFHJKLNPRSTUX'], capture_output=True, text=True).stdout.strip().replace(' ', '')
        if len(text) == 5 and text not in found:
            found.append(text)
    return found


def install():
    with Computer() as computer:
        if not until('live desktop', computer.bright, 240, 1):
            sys.exit(1)
        time.sleep(8)
        computer.do('key:meta_l-spc', 'wait:2', 'type:install', 'wait:2', 'key:ret', 'wait:5', 'shot:01-keyboard', 'click:1016,698', 'wait:5')
        computer.do('shot:02-disks', 'click:800,389', 'wait:2', 'shot:03-disk', 'click:1016,698', 'wait:3')
        computer.do('click:913,345', 'type:Mona Adel', 'click:913,434', f'type:{PASSWORD}', 'click:913,476', f'type:{PASSWORD}', 'wait:1', 'shot:04-user', 'click:1016,698', 'wait:4', 'shot:05-key')
        groups = read_group(f'{folder}/05-key.png', (872, 380, 942, 408))
        say(f'read {len(groups)} candidates')
        for group in groups:
            computer.do('click:923,524', 'key:ctrl-a', f'type:{group.lower()}', 'wait:1', 'click:1016,698', 'wait:3')
            if is_red(computer.color(945, 698)):
                break
        computer.do('shot:06-summary', 'click:555,429', 'wait:1', 'shot:07-confirmed', 'click:994,698', 'wait:4', 'shot:08-installing')
        begin = time.time()
        if not until('installed', lambda: is_blue(computer.color(985, 698)), 900, 5):
            computer.shot('09-end')
            sys.exit(1)
        say(f'the installation took {time.time() - begin:.0f} s')
        computer.do('wait:3', 'shot:09-installed', 'wait:5')


def start_menu(computer):
    """Esc in the first second, then safe graphics on the second page."""
    for _ in range(40):
        computer.keys('esc')
        time.sleep(0.2)
    computer.do('shot:m1-menu', 'key:down', 'wait:1', 'shot:m2-more', 'key:ret', 'wait:2', 'shot:m3-page', 'key:ret', 'wait:3', 'shot:m4-start')


def use():
    with Computer(medium=False) as computer:
        if STAGE == 'menu':
            start_menu(computer)
        for attempt in range(3):
            time.sleep(25)
            computer.shot(f'10-password-{attempt}')
            computer.do(f'type:{PASSWORD}', 'key:ret')
            if until('desktop from the disk', computer.bright, 90, 1):
                break
        else:
            sys.exit(1)
        time.sleep(10)
        computer.shot('11-first-desktop')
        computer.do(*app('terminal', 6), 'type:df -h /; free -m; systemd-analyze; cat /proc/cmdline; ls /etc/grub.d -l; ls /sys/firmware', 'key:ret', 'wait:6', 'shot:13-terminal', *quit_app)
        if STAGE != 'menu':
            {'free': android_free, 'play': android_play, 'code': code}[STAGE](computer)


def app(name, wait=5):
    return ['key:meta_l-spc', 'wait:2', f'type:{name}', 'wait:2', 'key:ret', f'wait:{wait}']


quit_app = ['key:meta_l-q', 'wait:2']


def wait_for(computer, name, parts, seconds):
    """A picture every half minute until one of these words is on the screen."""
    end, number, text = time.time() + seconds, 0, ''
    while time.time() < end:
        text = words(computer)
        number += 1
        computer.move(1300 + number % 2 * 40, 850)  # somebody is there, so the screen stays on
        if number % 6 == 1:
            computer.shot(f'{name}-{number // 6:02}')
        if any(part in text for part in parts):
            break
        time.sleep(4)
    computer.shot(f'{name}-end')
    say(f'{name}: {text[:300]}')
    return text


def look_inside(computer, name):
    computer.do(*app('terminal', 6), 'type:clear; free -m; df -h /; waydroid status; ps -eo rss,pcpu,comm --sort=-rss | head -12', 'key:ret', 'wait:6', f'shot:{name}', *quit_app)


def open_guide(computer):
    computer.do(*app('google play', 8), 'shot:20-play', 'click:1236,213', 'wait:6', 'shot:21-guide')
    say(words(computer)[:300])


def code(computer):
    """The code editor from the file of its build, because it has no release yet."""
    computer.do(*app('terminal', 6), 'type:curl -sO http://10.0.2.2:8000/uc.flatpak && flatpak install --user -y --bundle uc.flatpak > log; tail -3 log; expr 41000 + 723', 'key:ret')
    for number in range(90):
        computer.do('wait:10')
        computer.move(1300 + number % 2 * 40, 850)
        if '41723' in words(computer, (300, 100, 1300, 900)):
            break
    else:
        computer.shot('20-flatpak')
        sys.exit('The editor was not installed')
    computer.do('shot:20-flatpak', 'type:clear; mkdir -p code && cd code && git init -q . ; curl -sO http://10.0.2.2:8000/a.js; cat a.js; cd', 'key:ret', 'wait:2', 'shot:21-file', *quit_app)
    computer.do('key:meta_l-spc', 'wait:2', 'type:universal code', 'wait:3', 'shot:22-search', 'key:ret', 'wait:8', 'shot:23-open-08', 'wait:12', 'shot:24-open-20', 'wait:20', 'shot:25-open-40')
    computer.do(*app('terminal', 5), 'type:clear; free -m; ps -eo rss,pcpu,comm --sort=-rss | head -12; flatpak override --user --show io.github.mostafa_abd.UniversalCode; tail -3 .config/mimeapps.list', 'key:ret', 'wait:4', 'shot:26-inside', *quit_app)
    computer.do(*app('files', 5), 'shot:27-files')


def android_free(computer):
    open_guide(computer)
    # The link stands higher or lower, because the text above it is longer on small computers.
    for y in range(570, 660, 8):
        computer.do(f'click:755,{y}', 'wait:0.5')
        if 'Register this' not in words(computer):
            break
    computer.shot('22-free')
    text = wait_for(computer, '23-setup', ['Android is ready', 'not set up', 'Android was'], 1200)
    if 'ready' not in text:
        return look_inside(computer, '24-inside')
    look_inside(computer, '24-inside') if not press_blue(computer, 'Get F-Droid') else None
    computer.shot('25-fdroid')
    for number in range(1, 13):
        computer.do('wait:15', f'shot:26-fdroid-{number:02}')
    computer.do(*app('f-droid', 20), 'shot:27-open-20', 'wait:20', 'shot:27-open-40', 'wait:40', 'shot:27-open-80')
    look_inside(computer, '28-inside')
    computer.do('wait:3', 'shot:29-back', *quit_app, 'wait:60', 'shot:30-after')
    look_inside(computer, '31-inside')


def android_play(computer):
    open_guide(computer)
    if not press_blue(computer, 'Download'):
        return
    text = wait_for(computer, '23-setup', ['Registered', 'Paste the', 'Try Again', 'not set up'], 1500)
    if 'Paste' not in text and 'Registered' not in text:
        return look_inside(computer, '24-inside')
    # The page of Google opens. Nobody signs in.
    press_blue(computer, 'Open Page')
    computer.do('wait:12', 'shot:25-page', 'wait:15', 'shot:26-page', *quit_app, 'wait:3', 'shot:27-guide')
    computer.do('click:705,602', 'wait:6', 'shot:28-registered')
    press_blue(computer, 'Open Google Play')
    for number in range(8):
        computer.do('wait:20', f'shot:29-play-{number}')
    look_inside(computer, '30-inside')
    computer.do('wait:3', 'shot:31-back')


install()
use()
