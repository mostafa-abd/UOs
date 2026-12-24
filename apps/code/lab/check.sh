#!/bin/bash
# In the container: tries what an editor can do, with extensions from Open VSX.
# Usage: check.sh <folder for the results> <name> <command>...
set -u
out="$1" name="$2"
shift 2
mkdir -p /run/user/1000 "$out"
chown user: /run/user/1000
chmod 700 /run/user/1000
chmod 777 "$out"
runuser -u user -- /lab/desktop.sh > "$out/desktop.log" 2>&1 &
for _ in $(seq 100); do [ -e /tmp/desktop-ready ] && break; sleep 0.2; done
runuser -u user -- /lab/project.sh /home/user/sample
cat > /tmp/check-inside.sh <<'IN'
#!/bin/bash
set -a; . /tmp/session.env; set +a
out="$1" name="$2"; shift 2
home=/home/user/check/$name
mkdir -p "$home/data/User"
cat > "$home/data/User/settings.json" <<'S'
{ "window.titleBarStyle": "native", "window.autoDetectColorScheme": true, "telemetry.telemetryLevel": "off",
  "workbench.startupEditor": "none", "update.mode": "none", "extensions.ignoreRecommendations": true,
  "chat.disableAIFeatures": true, "clangd.arguments": ["--background-index=false"],
  "prettier.requireConfig": false, "basedpyright.analysis.typeCheckingMode": "basic",
  "python.defaultInterpreterPath": "/usr/bin/python3", "git.openRepositoryInParentFolders": "always" }
S
own=(--user-data-dir "$home/data" --extensions-dir "$home/extensions")
for one in ms-python.python ms-python.debugpy detachhead.basedpyright llvm-vs-code-extensions.vscode-clangd \
  rust-lang.rust-analyzer vadimcn.vscode-lldb esbenp.prettier-vscode; do
  timeout 240 "$@" "${own[@]}" --install-extension "$one" 2>&1 | tail -n 3
done
timeout 60 "$@" "${own[@]}" --list-extensions --show-versions
export CHECK_OUT="$out/$name-check.json"
if [ -n "${BIN:-}" ]; then set -- "$BIN"; fi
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
found = json.load(open(sys.argv[1]))
for key, value in found.items():
    print(key, "::", value if not isinstance(value, dict) else ("OK " if value["ok"] else "NO ") + str(value["seconds"]) + " s  " + str(value.get("answer", value.get("error"))))
P
IN
chmod +x /tmp/check-inside.sh
runuser -u user --preserve-environment -- /tmp/check-inside.sh "$out" "$name" "$@"
tail -n 25 "$out/$name-check.log"
