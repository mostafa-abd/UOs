"""The folders of the tabs, for the next start. Only when apps open again after a restart."""
import json
import os

from .look import read_json

FILE = '.local/share/universal-os/terminal-tabs.json'
MOST = 40


def locked_places(mounts):
    """Where folders with a password are open, from the text of /proc/self/mountinfo."""
    places = []
    for line in mounts.splitlines():
        before, _, after = line.partition(' - ')
        fields = before.split(' ')
        if after.startswith('fuse.gocryptfs') and len(fields) > 4:
            places.append(fields[4].encode().decode('unicode_escape').encode('latin-1').decode('utf-8', 'replace'))
    return places


def can_keep(folder, locked):
    """No word about what is in a folder with a password."""
    return not any(folder == place or folder.startswith(place.rstrip('/') + '/') for place in locked)


def pack(windows, locked):
    """`windows` are pairs of the folders of all tabs and the place of the one in front."""
    kept = []
    for folders, front in windows:
        good = [(at, folder) for at, folder in enumerate(folders) if folder and can_keep(folder, locked)]
        if good:
            at = next((place for place, (old, _) in enumerate(good) if old == front), 0)
            kept.append({'tabs': [folder for _, folder in good][:MOST], 'at': min(at, MOST - 1)})
    return {'windows': kept[:MOST]}


def unpack(found):
    """The same pairs again. Folders that are gone have no tab any more."""
    windows = found.get('windows')
    result = []
    for window in windows[:MOST] if isinstance(windows, list) else []:
        tabs = window.get('tabs') if isinstance(window, dict) else None
        folders = [(at, one) for at, one in enumerate(tabs[:MOST] if isinstance(tabs, list) else []) if isinstance(one, str) and os.path.isdir(one)]
        if folders:
            front = next((place for place, (old, _) in enumerate(folders) if old == window.get('at')), 0)
            result.append(([folder for _, folder in folders], front))
    return result


def read(home):
    return unpack(read_json(os.path.join(home, FILE)))


def forget(home):
    try:
        os.unlink(os.path.join(home, FILE))
    except FileNotFoundError:
        pass


def write(home, windows):
    try:
        with open('/proc/self/mountinfo', encoding='utf-8', errors='replace') as file:
            locked = locked_places(file.read())
    except OSError:
        return
    path = os.path.join(home, FILE)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    # A new file takes the place of the old one, so there is always a whole one.
    with open(f'{path}.new', 'w', encoding='utf-8', opener=lambda name, flags: os.open(name, flags, 0o600)) as file:
        json.dump(pack(windows, locked), file, ensure_ascii=False)
    os.replace(f'{path}.new', path)
