#!/bin/bash
# Connects a folder with a server on this same computer, for the trial of backups in keep.yml. Only for a
# container that is thrown away.
# Usage: keep-server.sh windows|sftp folder
set -euo pipefail

export DEBIAN_FRONTEND=noninteractive
useradd --create-home nas
mkdir -p /srv/share
chown nas /srv/share

if [ "$1" = windows ]; then
  apt-get install -qy --no-install-recommends samba cifs-utils > /dev/null
  printf '%s\n' '[global]' 'server role = standalone server' '[share]' 'path = /srv/share' 'read only = no' > /etc/samba/smb.conf
  printf 'trial\ntrial\n' | smbpasswd -s -a nas
  smbd --daemon
  for _ in $(seq 20); do
    mount -t cifs //127.0.0.1/share "$2" -o "username=nas,password=trial,uid=$(id -u),gid=$(id -g),nosuid,nodev,noexec" && exit
    sleep 1
  done
  exit 1
fi

apt-get install -qy --no-install-recommends openssh-server sshfs > /dev/null
mkdir -p /run/sshd ~/.ssh /home/nas/.ssh
ssh-keygen -q -t ed25519 -N '' -f ~/.ssh/id_ed25519
cp ~/.ssh/id_ed25519.pub /home/nas/.ssh/authorized_keys
chown -R nas /home/nas/.ssh
/usr/sbin/sshd
sshfs -o StrictHostKeyChecking=accept-new,idmap=user,nosuid,nodev,noexec nas@127.0.0.1:/srv/share "$2"
