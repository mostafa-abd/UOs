# A client without a window: does it hear about the group?
import os, socket, struct, sys
s = socket.socket(socket.AF_UNIX); s.connect(os.environ['XDG_RUNTIME_DIR'] + '/' + os.environ['WAYLAND_DISPLAY'])
def msg(o, op, a=b''): s.sendall(struct.pack('=II', o, (8 + len(a)) << 16 | op) + a)
def text(t): b = t.encode() + b'\0'; return struct.pack('=I', len(b)) + b + b'\0' * (-len(b) % 4)
msg(1, 1, struct.pack('=I', 2))
buf = b''
while True:
    while len(buf) < 8 or len(buf) < struct.unpack('=II', buf[:8])[1] >> 16:
        part, fds, _, _ = socket.recv_fds(s, 4096, 8)
        for fd in fds: print('fd', os.lseek(fd, 0, 2)); os.close(fd)
        if not part: sys.exit()
        buf += part
    o, w = struct.unpack('=II', buf[:8]); size = w >> 16; op = w & 0xffff; a = buf[8:size]; buf = buf[size:]
    if o == 2 and op == 0:
        name, l = struct.unpack('=II', a[:8]); iface = a[8:8 + l - 1].decode()
        print('global', iface, struct.unpack('=I', a[-4:])[0])
        if iface == 'wl_seat': msg(2, 0, struct.pack('=I', name) + text(iface) + struct.pack('=II', 5, 3)); msg(3, 1, struct.pack('=I', 4))
    elif o == 4: print('keyboard', op, struct.unpack(f'={len(a)//4}I', a))
    elif o == 1: print('display', op, a)
    sys.stdout.flush()
