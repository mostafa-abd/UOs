#!/usr/bin/python3 -I
"""Starts one editor in a group of its own and writes down how long it takes and what it uses.

Runs as root in the container. Usage: measure.py <name> <run> <folder for the results>
"""
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy
from PIL import Image

NAME, RUN, OUT = sys.argv[1], sys.argv[2], Path(sys.argv[3])
GROUPS = Path("/sys/fs/cgroup")
GROUP = GROUPS / "app"
PROJECT = os.environ.get("PROJECT", "/home/user/vue")
FILE = os.environ.get("FILE", "/home/user/vue/packages/reactivity/src/effect.ts")
SETTLE = int(os.environ.get("SETTLE", "60"))
IDLE = int(os.environ.get("IDLE", "60"))

SETTINGS = {
    "workbench.startupEditor": "none",
    "security.workspace.trust.enabled": False,
    "telemetry.telemetryLevel": "off",
    "update.mode": "none",
    "editor.minimap.enabled": False,
    "editor.cursorBlinking": "solid",
    "extensions.autoUpdate": False,
    "extensions.autoCheckUpdates": False,
    "extensions.ignoreRecommendations": True,
    "chat.disableAIFeatures": True,
    "window.titleBarStyle": "native",
    "workbench.secondarySideBar.defaultVisibility": "hidden",
}

HOMES = Path("/home/user/lab")
OPEN = [PROJECT, FILE] if PROJECT else []
CODE = ["--user-data-dir", f"{HOMES}/{NAME}/data", "--extensions-dir", f"{HOMES}/{NAME}/extensions", *OPEN]
APPS = {
    "rscode": ["flatpak", "run", "io.github.rokartur.rscode", *CODE],
    "vscode": ["flatpak", "run", "com.visualstudio.code", *CODE],
    "codium": ["flatpak", "run", "com.vscodium.codium", *CODE],
    "zed": ["flatpak", "run", "dev.zed.Zed", "--user-data-dir", f"{HOMES}/zed/data", *OPEN],
}
ZED = {
    "telemetry": {"diagnostics": False, "metrics": False},
    "auto_update": False,
    "session": {"trust_all_worktrees": True},
}
EXTRA = {"zed": {"ZED_ALLOW_EMULATED_GPU": "1"}}


def session():
    lines = Path("/tmp/session.env").read_text().splitlines()
    return dict(line.split("=", 1) for line in lines if "=" in line)


def as_user(command, **more):
    return subprocess.run(["runuser", "-u", "user", "--", *command], env={**os.environ, **session()}, **more)


def prepare():
    home = HOMES / NAME
    shutil.rmtree(home, ignore_errors=True)
    if NAME != "zed":
        (home / "data/User").mkdir(parents=True)
        (home / "data/User/settings.json").write_text(json.dumps(SETTINGS))
        stamp = home / "extensions/uos.stamp-1.0.0"
        shutil.copytree("/lab/stamp", stamp)
    if NAME == "zed":
        (home / "data/config").mkdir(parents=True)
        (home / "data/config/settings.json").write_text(json.dumps(ZED))
    subprocess.run(["chown", "-R", "user:", str(HOMES)], check=True)
    Path("/home/user/stamp").unlink(missing_ok=True)


def groups():
    """The container's own processes leave the top group, so that groups below it can be counted."""
    inner = GROUPS / "init"
    inner.mkdir(exist_ok=True)
    for pid in (GROUPS / "cgroup.procs").read_text().split():
        try:
            (inner / "cgroup.procs").write_text(pid)
        except OSError:
            pass
    (GROUPS / "cgroup.subtree_control").write_text("+cpu +memory")
    if GROUP.exists():
        GROUP.rmdir()
    GROUP.mkdir()


def used():
    lines = (GROUP / "cpu.stat").read_text().splitlines()
    return int(dict(line.split() for line in lines)["usage_usec"]) / 1e6


def picture(name=None):
    """The screen as it is now, and a copy of it for the results."""
    as_user(["grim", "-t", "ppm", "/tmp/look.ppm"], check=False)
    image = Image.open("/tmp/look.ppm")
    if name:
        image.save(OUT / name)
    return image


def text_is_there():
    """The middle of the window has many edges once the lines of the file are drawn."""
    image = picture().convert("L")
    part = numpy.asarray(image, dtype=int)[200:560, 420:1000]
    return int((abs(numpy.diff(part, axis=1)) > 40).sum()) > 2500


def memory():
    total, parts = 0, []
    for pid in (GROUP / "cgroup.procs").read_text().split():
        try:
            rollup = Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()
            line = Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")
        except OSError:
            continue
        size = sum(int(row.split()[1]) for row in rollup if row.startswith(("Pss:", "SwapPss:"))) / 1024
        total += size
        parts.append((round(size), line[:160]))
    stat = dict(row.split() for row in (GROUP / "memory.stat").read_text().splitlines())
    return {
        "pss": round(total),
        "own": round((int(stat["anon"]) + int(stat["shmem"])) / 2**20),
        "peak": round(int((GROUP / "memory.peak").read_text()) / 2**20),
        "processes": len(parts),
        "parts": sorted(parts, reverse=True),
    }


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    prepare()
    groups()
    Path("/proc/sys/vm/drop_caches").write_text("3")
    log = open(OUT / f"{NAME}-{RUN}.log", "wb")
    env = {**os.environ, **session(), **EXTRA.get(NAME, {})}
    enter = f"echo $$ > {GROUP}/cgroup.procs; exec runuser -u user -- \"$@\""
    began = time.time()
    app = subprocess.Popen(["sh", "-c", enter, "sh", *APPS[NAME]], env=env, stdout=log, stderr=log, start_new_session=True, cwd="/home/user")
    result = {"app": NAME, "run": int(RUN), "window": None, "text": None, "extensions": None}
    while time.time() - began < 120:
        if result["window"] is None:
            listed = as_user(["wlrctl", "toplevel", "list"], capture_output=True, text=True).stdout.strip()
            if listed:
                result["window"] = round(time.time() - began, 1)
                result["title"] = listed
        elif PROJECT and result["text"] is None and text_is_there():
            result["text"] = round(time.time() - began, 1)
        if Path("/home/user/stamp").exists() and result["extensions"] is None:
            result["extensions"] = round(int(Path("/home/user/stamp").read_text()) / 1000 - began, 1)
        if result["window"] and (result["text"] or not PROJECT) and (result["extensions"] or NAME == "zed"):
            break
        if app.poll() not in (None, 0):
            break
        time.sleep(0.3)
    time.sleep(SETTLE)
    before = used()
    time.sleep(IDLE)
    result["idle_cpu"] = round((used() - before) / IDLE * 100, 2)
    result.update(memory())
    picture(f"{NAME}-{RUN}.png")
    # A click into the text, then the cursor goes down line by line, as with a held key.
    before = used()
    began = time.time()
    keys = [part for _ in range(200) for part in ("-k", "Down", "-s", "50")]
    as_user(["wtype", *keys])
    result["scroll_cpu"] = round((used() - before) / (time.time() - began) * 100, 1)
    picture(f"{NAME}-{RUN}-scrolled.png")
    result["ended"] = app.poll()
    (OUT / f"{NAME}-{RUN}.json").write_text(json.dumps(result, indent=1))
    print(json.dumps({key: value for key, value in result.items() if key != "parts"}))
    for size, line in result["parts"]:
        print("   ", size, line)
    (GROUP / "cgroup.kill").write_text("1")
    time.sleep(2)


main()
