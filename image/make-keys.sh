#!/usr/bin/env bash
# Makes the two keys for the updates of Universal OS, once in the life of the project. The owner runs
# it and types the passwords: ../docs/releasing.md. Works on Linux and in Git Bash on Windows.
#   ./make-keys.sh [folder]     makes the keys, by default in "universal-os-keys" in your own folder
#   ./make-keys.sh --github [folder]     only hands the first key to GitHub again
# Needs gpg 2.4 and gh, signed in as the owner of the repository.
set -euo pipefail
umask 077

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
public="${KEYS:-$here/package/update-keys.asc}"
temp="$(mktemp -d)"
mkdir "$temp/1" "$temp/2" "$temp/check"
trap 'gpgconf --homedir "$temp/1" --kill all 2> /dev/null || true
      gpgconf --homedir "$temp/2" --kill all 2> /dev/null || true
      gpgconf --homedir "$temp/check" --kill all 2> /dev/null || true
      rm -rf "$temp"' EXIT

stop() { echo "$*" >&2; exit 1; }

# $1 number of the key: gpg that knows only this key and takes its password from the variable "password"
with_key() {
  local home="$temp/$1"
  shift
  gpg --homedir "$home" --batch --yes --quiet --pinentry-mode loopback --passphrase-fd 3 "$@" 3<<< "$password"
}

ask_password() {
  local again
  while true; do
    read -rsp "Password for key $1 (you do not see what you type): " password; echo
    [ ${#password} -ge 12 ] || { echo '  Too short. Take at least 12 characters, such as four words.'; continue; }
    read -rsp '  The same password again: ' again; echo
    [ "$password" = "$again" ] && return
    echo '  These two were not the same.'
  done
}

# $1 number, $2 how long its signing part counts
make_key() {
  local place="$folder/key-$1" fingerprint
  with_key "$1" --quick-gen-key "Universal OS updates $1" ed25519 cert never
  fingerprint="$(with_key "$1" --list-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }')"
  with_key "$1" --quick-add-key "$fingerprint" ed25519 sign "$2"
  mkdir -p "$place"
  with_key "$1" --armor --export > "$place/public.asc"
  with_key "$1" --armor --export-secret-keys > "$place/secret.asc"
  with_key "$1" --armor --export-secret-subkeys > "$place/signing.asc"
}

# Signs as the workflow does, and checks the signature as the installed systems do.
try_key() {
  with_key check --import "$folder/key-$1/signing.asc"
  echo 'a try' > "$temp/text"
  with_key check --digest-algo SHA512 --clearsign --output "$temp/signed" "$temp/text" 2> /dev/null || return 1
  gpg --homedir "$temp/check" --batch --quiet --yes --dearmor --output "$temp/public.gpg" "$public"
  gpgv --keyring "$temp/public.gpg" "$temp/signed" 2> /dev/null
}

to_github() {
  local repo owner
  repo="$(cd "$here" && gh repo view --json nameWithOwner --jq .nameWithOwner)" || return 1
  owner="$(gh api user --jq .id)" || return 1
  # The secrets lie in this environment, and a run gets them only after the owner has allowed it.
  gh api --method PUT "repos/$repo/environments/updates" --silent --input - << END || return 1
{ "reviewers": [{ "type": "User", "id": $owner }],
  "deployment_branch_policy": { "protected_branches": false, "custom_branch_policies": true } }
END
  gh secret set UPDATE_SIGNING_KEY --repo "$repo" --env updates < "$folder/key-1/signing.asc" || return 1
  printf '%s' "$password" | gh secret set UPDATE_SIGNING_PASSWORD --repo "$repo" --env updates
}

only_github=
if [ "${1:-}" = --github ]; then only_github=yes; shift; fi
folder="${1:-$HOME/universal-os-keys}"
command -v gpg gpgv gh > /dev/null || stop 'gpg or gh is missing.'

if [ "$only_github" ]; then
  [ -f "$folder/key-1/signing.asc" ] || stop "There is no key in $folder."
  read -rsp 'Password of key 1: ' password; echo
  try_key 1 || stop 'This is not the password of key 1.'
else
  [ ! -e "$public" ] || stop "There are keys already: $public. New ones would cut off all installed systems."
  [ ! -e "$folder/key-1" ] && [ ! -e "$folder/key-2" ] || stop "There are keys already in $folder."
  echo 'Key 1 signs the updates. Key 2 is for the day when key 1 is lost or stolen.'
  echo 'Give each a password of its own and write both on paper. Nobody can bring them back.'
  ask_password 1
  make_key 1 2y
  first="$password"
  ask_password 2
  make_key 2 10y
  password="$first"
  gpg --homedir "$temp/check" --batch --quiet --import "$folder/key-1/public.asc" "$folder/key-2/public.asc"
  gpg --homedir "$temp/check" --batch --armor --export > "$public"
  try_key 1 || stop 'The keys do not work. Delete them and start again.'
  echo "The keys are ready and were tried: $folder"
fi

[ "${GITHUB:-yes}" = yes ] || exit 0
to_github || stop "The keys are ready, but GitHub did not take key 1. Try that again with: $0 --github \"$folder\""
echo
echo 'GitHub has the signing part of key 1. Now copy the folder key-2 to a USB stick, check that it'
echo "opens there, and delete it here: $folder/key-2"
echo 'Keep a copy of key-1 on another stick.'
