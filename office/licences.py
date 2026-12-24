#!/usr/bin/env python3
"""Writes the licences of all libraries that a program is made of: licences.py FOLDER > FILE

FOLDER holds the sources, with the libraries in the place where cargo keeps them. The same text is
written once, with the names of all libraries that come with it.
"""
import json
import pathlib
import subprocess
import sys

TARGET = "x86_64-unknown-linux-gnu"
NAMES = ("licen", "copying", "copyright", "notice", "unlicense")


def used(about):
    """The libraries inside the program: no tests, and not what only helps to build it."""
    links = {node["id"]: node["deps"] for node in about["resolve"]["nodes"]}
    todo, seen = list(about["workspace_members"]), set()
    while todo:
        one = todo.pop()
        if one in seen:
            continue
        seen.add(one)
        todo += [link["pkg"] for link in links[one] if any(kind["kind"] is None for kind in link["dep_kinds"])]
    return [one for one in about["packages"] if one["id"] in seen]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    command = ["cargo", "metadata", "--format-version=1", "--locked", "--offline", f"--filter-platform={TARGET}"]
    about = json.loads(subprocess.run(command, cwd=sys.argv[1], check=True, stdout=subprocess.PIPE).stdout)
    texts, without = {}, []
    for one in sorted(used(about), key=lambda one: (one["name"], one["version"])):
        if one["source"] is None:
            continue  # A part of the program itself.
        title = f'{one["name"]} {one["version"]} ({one["license"] or one["license_file"] or "see its text"})'
        folder = pathlib.Path(one["manifest_path"]).parent
        files = [file for file in sorted(folder.iterdir()) if file.is_file() and file.name.lower().startswith(NAMES)]
        for file in files:
            texts.setdefault(file.read_text("utf-8", "replace").strip(), []).append(title)
        if not files:
            without.append(f'{title}, by {", ".join(one["authors"]) or "its authors"}, {one["repository"] or "crates.io"}')
    line = "=" * 80
    for text, names in texts.items():
        print(line, *dict.fromkeys(names), line, text, "", sep="\n")
    if without:
        print(line, "These name their licence, but bring no text of it:", *without, line, sep="\n")


main()
