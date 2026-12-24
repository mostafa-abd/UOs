"""Temporary: pictures of the start menu."""
import os, sys, time
source = open('image/test-screens.py', encoding='utf-8').read()
exec(compile(source[: -len('main()\n')], 'screens', 'exec'))
os.environ['DISK'] = os.path.abspath('menu.raw')
folder = os.path.abspath('pictures')
computer = Computer('/dev/null', folder)
at = next(i for i, part in enumerate(computer.options) if 'media=cdrom' in part)
del computer.options[at - 1 : at + 3]
with computer:
    for number in range(16):
        time.sleep(0.5)
        computer.shot(f'0-{number:02}')
    if len(sys.argv) > 1:
        sys.exit()
    computer.ask('system_reset')
    time.sleep(3.2)
    computer.keys('down'); time.sleep(0.6); computer.shot('1-windows')
    computer.keys('down'); time.sleep(0.6); computer.shot('2-more')
    computer.keys('ret'); time.sleep(1); computer.shot('3-page')
    computer.keys('down'); computer.keys('down'); time.sleep(0.6); computer.shot('4-page')
    computer.keys('esc'); time.sleep(1); computer.shot('5-back')
    computer.keys('c'); time.sleep(1); computer.shot('6-console')
