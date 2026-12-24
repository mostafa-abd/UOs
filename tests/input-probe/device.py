import os, time
from evdev import UInput, ecodes as e
keys = UInput({e.EV_KEY: list(range(1, 240))}, name='probe keyboard')
mouse = UInput({e.EV_KEY: list(range(0x110, 0x118)), e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL, e.REL_HWHEEL]}, name='probe mouse')
def press(*codes):
    for c in codes: keys.write(e.EV_KEY, c, 1); keys.syn(); time.sleep(.03)
    for c in reversed(codes): keys.write(e.EV_KEY, c, 0); keys.syn(); time.sleep(.03)
while not os.path.exists('/tmp/go'): time.sleep(.1)
press(e.KEY_LEFTMETA, e.KEY_SPACE)
press(e.KEY_A)
press(e.KEY_LEFTALT, e.KEY_LEFTSHIFT)
press(e.KEY_A)
press(e.KEY_LEFTMETA, e.KEY_Q)
press(e.KEY_LEFTALT, e.KEY_LEFTSHIFT)
press(e.KEY_A)
for b in range(0x111, 0x118):
    mouse.write(e.EV_KEY, b, 1); mouse.syn(); time.sleep(.03)
    mouse.write(e.EV_KEY, b, 0); mouse.syn(); time.sleep(.03)
mouse.write(e.EV_REL, e.REL_HWHEEL, 1); mouse.syn(); time.sleep(.1)
time.sleep(30)
