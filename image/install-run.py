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


def say(text):
    print(f'{time.time() - started:5.0f} s  {text}', flush=True)


class Computer(screens.Computer):
    """Keeps what the firmware wrote, and can start without the medium."""

    def __init__(self, medium=True):
        super().__init__(iso, folder)
        if os.path.exists(VARS):
            shutil.copy(VARS, f'{self.work}/vars.fd')
        if not medium:
            at = next(i for i, part in enumerate(self.options) if 'media=cdrom' in part)
            del self.options[at - 1 : at + 3]
        self.options = [o.replace(f'file:{folder}/serial.txt', f'file:{folder}/serial-{"live" if medium else "disk"}.txt') for o in self.options]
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


def use():
    with Computer(medium=False) as computer:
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
        app = lambda name, wait=5: ['key:meta_l-spc', 'wait:2', f'type:{name}', 'wait:2', 'key:ret', f'wait:{wait}']
        quit_app = ['key:meta_l-q', 'wait:2']
        computer.do(*app('weather'), 'click:440,180', 'type:Cairo', 'wait:6', 'key:down', 'key:ret', 'wait:8', *quit_app)
        computer.do(*app('reminders'), 'click:740,250', 'type:Water the plants', 'key:ret', 'wait:1', 'type:Back up the laptop', 'key:ret', 'wait:2', *quit_app)
        computer.do(*app('files'), 'shot:12-files', *quit_app)
        computer.do(*app('terminal', 6), 'type:df -h / /home; free -m; systemctl --failed --no-pager; systemd-analyze', 'key:ret', 'wait:6', 'shot:13-terminal', *quit_app)
        computer.do(*app('store', 15), 'shot:14-store', 'click:871,668')
        for number in range(1, 13):
            computer.do('wait:20', f'shot:15-vlc-{number:02}')
        computer.do(*quit_app, *app('vlc', 15), 'shot:16-vlc', *quit_app)
        computer.do(*app('terminal', 6), 'type:clear; flatpak list --app; df -h /; free -m', 'key:ret', 'wait:6', 'shot:17-terminal')


install()
use()
