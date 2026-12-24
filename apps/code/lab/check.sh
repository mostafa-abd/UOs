#!/bin/bash
# In the container, after start.sh, as the user: tries what an editor can do, with extensions from Open VSX.
# Usage: check.sh <folder for the results> <name> <command>...
set -u
set -a; . /tmp/session.env; set +a
# What the bridge does: the app finds the tools that are installed as parts of Flatpak.
flatpak override --user --env=PATH=/app/bin:/usr/bin:/usr/lib/sdk/llvm21/bin:/usr/lib/sdk/node24/bin:/usr/lib/sdk/rust-stable/bin io.github.rokartur.rscode
flatpak run --command=bash io.github.rokartur.rscode -c 'clangd --version | head -1; node --version; cargo --version; g++ --version | head -1; python3 --version; git --version'
out="$1" name="$2"
shift 2
home=/home/user/check/$name
mkdir -p "$home/data/User"
/lab/project.sh /home/user/sample
python3 - "$home/data/User/settings.json" <<'P'
import json, sys
settings = json.load(open("/lab/settings.json"))
settings.update({
    "clangd.arguments": ["--background-index=false"], "prettier.requireConfig": False,
    "basedpyright.analysis.typeCheckingMode": "basic", "python.defaultInterpreterPath": "/usr/bin/python3",
    "git.openRepositoryInParentFolders": "always",
})
json.dump(settings, open(sys.argv[1], "w"))
P
# The entry on Open VSX fetches its debugger only after a question, so the complete file from its makers is used.
curl -fsSL -o /home/user/codelldb.vsix https://github.com/vadimcn/codelldb/releases/download/v1.12.3/codelldb-linux-x64.vsix
own=(--user-data-dir "$home/data" --extensions-dir "$home/extensions")
for one in ms-python.python ms-python.debugpy detachhead.basedpyright llvm-vs-code-extensions.vscode-clangd \
  rust-lang.rust-analyzer /home/user/codelldb.vsix esbenp.prettier-vscode; do
  timeout 240 "$@" "${own[@]}" --install-extension "$one" 2>&1 | tail -n 3
done
timeout 60 "$@" "${own[@]}" --list-extensions --show-versions
export CHECK_OUT="$out/$name-check.json"
# The command "rscode" returns at once, the program itself stays until the checks are over.
set -- flatpak run --command=/app/lib/rscode/rscode io.github.rokartur.rscode
timeout 900 "$@" /home/user/sample "${own[@]}" --disable-workspace-trust --skip-welcome \
  --extensionDevelopmentPath=/lab/check --extensionTestsPath=/lab/check/tests > "$out/$name-check.log" 2>&1 &
for i in $(seq 60); do
  sleep 15
  grim "$out/$name-look-$(printf %02d "$i").png"
  kill -0 $! 2> /dev/null || break
done
wait $!
echo "$name ended with $?"
python3 - "$CHECK_OUT" <<'P'
import json, sys
for key, value in json.load(open(sys.argv[1])).items():
    if isinstance(value, dict):
        value = ("OK " if value["ok"] else "NO ") + str(value["seconds"]) + " s  " + str(value.get("answer", value.get("error")))
    print(key, "::", value)
P
