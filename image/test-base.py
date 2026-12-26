"""Upgrades the virtual computer of test-keep.py to the next Debian, as a release would offer it that is
ready for it. While that Debian is not out, this is "testing". Runs as a part of test-keep.py.
"""
import time

OLD, NEW, NUMBER = 'trixie', 'forky', 14
# Puts so much of the new Debian in before the power goes.
CUT_AFTER = 400


def codename(machine):
    return machine.run('. /etc/os-release; echo $VERSION_CODENAME').strip()


def offer(keep, machine, name):
    """A usual update brings the release that is ready for the next Debian."""
    machine.keeper('update')
    time.sleep(3)
    state = keep.wait_for_update(machine)
    keep.check(f'{name}: the release is installed', not state['error'], state['error'])
    keep.restart(machine, f'{name}-release')
    machine.run('for i in $(seq 60); do [ -e /boot/universal-os/trial ] || exit 0; sleep 2; done; exit 1', 150)
    base = machine.keeper('base')
    keep.check(f'{name}: the next Debian is offered', base['offered'] and base['next'] == NUMBER, base)
    # Virtual computers have no battery, so this only has to be a good connection.
    machine.keeper('base-load')
    end, shown = time.time() + 3600, None
    while time.time() < end:
        time.sleep(5)
        base = machine.keeper('base')
        if not base['running']:
            break
        if (base['step'], (base['percent'] or 0) // 10) != shown:
            shown = (base['step'], (base['percent'] or 0) // 10)
            print('  ', *shown, flush=True)
    print({key: value for key, value in base.items() if key != 'ready'}, base['ready'])
    if not base['ready']:
        raise RuntimeError(f'It is not ready: {base["error"]}\n{log(machine)}')
    keep.check(f'{name}: the system is still the old one', codename(machine) == OLD)


def log(machine):
    return machine.run('journalctl -b --no-pager -u universal-os-base.service -u universal-os-base-offline.service | tail -n 40; tail -n 40 /var/log/apt/term.log', may_fail=True)


def begin(machine):
    """Asks for it, and waits for the start that only upgrades."""
    machine.keeper('base-start')
    before = machine.run('cat /proc/sys/kernel/random/boot_id')
    machine.run('systemd-run --on-active=1 systemctl reboot', may_fail=True)
    end = time.time() + 300
    while time.time() < end:
        time.sleep(3)
        try:
            if machine.run('cat /proc/sys/kernel/random/boot_id', 5) != before:
                return
        except OSError:
            pass
    raise RuntimeError('The computer did not start for the upgrade')


def wait_for_usual_start(machine, name, seconds=5400):
    """Until the desktop runs again. Takes a picture of the upgrade now and then."""
    end, turn = time.time() + seconds, 0
    while time.time() < end:
        time.sleep(10)
        turn += 1
        try:
            if turn in (2, 12, 60, 150):
                machine.shot(f'{name}-at-work-{turn}')
            # Asked in one go, because the computer can start again between two questions.
            if machine.run('systemctl is-active universal-os.service', 20, may_fail=True).strip() == 'active':
                return
            if turn % 12 == 0:
                print('  ', machine.run('systemctl is-active universal-os-base-offline.service; grep -c " unpack " /var/log/dpkg.log; tail -n 1 /var/log/dpkg.log', 20, may_fail=True).split('\n'), flush=True)
        except OSError:
            pass
    machine.shot(f'{name}-stuck')
    raise RuntimeError(f'The upgrade did not end\n{log(machine)}')


def settled(machine):
    machine.run('for i in $(seq 90); do [ -e /boot/universal-os/trial ] || exit 0; sleep 2; done; exit 1', 200)


def upgrade(keep, work, pictures):
    keep.say('An upgrade to the next Debian')
    keep.take_updated(work)
    with keep.Machine(work, pictures) as machine:
        keep.wait_for_desktop(machine, 'base-1')
        offer(keep, machine, 'base')
        before = keep.look(machine)
        begin(machine)
        wait_for_usual_start(machine, 'base')
        keep.wait_for_desktop(machine, 'base-2')
        print(log(machine)[-3000:])
        keep.check('it is the next Debian', codename(machine) == NEW, codename(machine))
        keep.compare('after the upgrade', before, keep.look(machine))
        settled(machine)
        base = machine.keeper('base')
        keep.check('it is not offered again', not base['offered'] and base['now'] == NUMBER and not base['error'], base)
        keep.check('the way back has a date', bool(base['back']), base)
        sources = machine.run('grep -hv "^#" /etc/apt/sources.list /etc/apt/sources.list.d/* /etc/apt/preferences.d/*', may_fail=True)
        keep.check('the sources are the new ones', NEW in sources and OLD not in sources, sources)
        keep.check('nothing waits any more', machine.run('ls -d /home/.next-base /system-update 2> /dev/null', may_fail=True) == '')
        failed = [line.split()[0] for line in machine.run('systemctl --failed --no-legend --plain').splitlines()]
        why = machine.run(f'journalctl -b --no-pager -n 40 -u {failed[0]}; journalctl -b --no-pager -k | grep -i segfault; coredumpctl --no-pager 2> /dev/null', may_fail=True) if failed else ''
        keep.check('no unit has failed', not failed, f'{failed}\n{why}')
        machine.keeper('update')
        time.sleep(3)
        state = keep.wait_for_update(machine)
        keep.check('the usual updates go on', not state['error'] and not state['missed'], f'{state["error"]} {state["missed"]}')

        keep.say('Back to the old Debian by hand')
        machine.put(f'{keep.HOME}/Documents/Newer.txt', b'newer\n', mode='644')
        before = keep.look(machine)
        machine.keeper('back', version=base['back']['name'], password=keep.PASSWORD)
        keep.restart(machine, 'base-3')
        keep.check('it is the old Debian', codename(machine) == OLD, codename(machine))
        keep.compare('after going back', before, keep.look(machine))


def cut(keep, work, pictures):
    keep.say('The power goes in the middle of the upgrade')
    keep.take_updated(work)
    with keep.Machine(work, pictures) as machine:
        keep.wait_for_desktop(machine, 'base-cut-1')
        offer(keep, machine, 'base-cut')
        before = keep.look(machine)
        start = int(machine.run('grep -c " unpack " /var/log/dpkg.log || true'))
        begin(machine)
        machine.run(f'for i in $(seq 1500); do [ "$(grep -c " unpack " /var/log/dpkg.log)" -gt {start + CUT_AFTER} ] && exit; sleep 1; done; exit 1', 1560)
        machine.shot('base-cut-2')
        machine.process.kill()
    with keep.Machine(work, pictures) as machine:
        keep.wait_for_desktop(machine, 'base-cut-3')
        settled(machine)
        went_back(keep, machine, before, 'after the power cut')


def fail(keep, work, pictures):
    keep.say('The new Debian does not show the desktop')
    keep.take_updated(work)
    with keep.Machine(work, pictures) as machine:
        keep.wait_for_desktop(machine, 'base-fails-1')
        machine.put('/etc/systemd/system/universal-os.service.d/trial.conf', f"[Service]\nExecCondition=/bin/sh -c '! grep -q {NEW} /etc/os-release'\n".encode(), owner='root', mode='644')
        offer(keep, machine, 'base-fails')
        before = keep.look(machine)
        begin(machine)
        wait_for_usual_start(machine, 'base-fails')
        keep.wait_for_desktop(machine, 'base-fails-2')
        settled(machine)
        went_back(keep, machine, before, 'after a failed start')


def went_back(keep, machine, before, what):
    keep.check(f'{what}: it is the old Debian', codename(machine) == OLD, codename(machine))
    keep.compare(what, before, keep.look(machine))
    base = machine.keeper('base')
    keep.check(f'{what}: the user can read what happened', bool(base['failed']), base)
    print('  the user reads:', (machine.keeper('updates').get('undone') or {}).get('text'))


PARTS = {'base': upgrade, 'base-cut': cut, 'base-fails': fail}
