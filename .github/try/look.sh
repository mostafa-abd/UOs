#!/usr/bin/env bash
set -x
export DEBIAN_FRONTEND=noninteractive
mkdir -p /tmp/out
sed -i 's/^Components: main$/Components: main non-free/' /etc/apt/sources.list.d/debian.sources
apt-get update -qq
apt-get install -y --no-install-recommends flatpak curl ca-certificates zstd python3 > /dev/null
echo "=== what is added"
apt-get install -s --no-install-recommends 7zip 7zip-rar libarchive-tools xz-utils | grep '^Inst'
dpkg -l | grep -E 'xz-utils|bubblewrap|libarchive|bzip2|gzip'
df -k / > /tmp/d1
apt-get install -y --no-install-recommends 7zip 7zip-rar libarchive-tools | tail -20
useradd -m user
echo "=== rar as a user"
cat > /tmp/rar.sh <<'R'
set -x
cd; mkdir -p r/lists/partial r/cache/archives/partial r/etc
cat > r/etc/rar.sources <<'S'
Types: deb
URIs: https://deb.debian.org/debian
Suites: trixie
Components: non-free
Architectures: amd64
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
S
O="-o Dir::Etc::SourceList=$HOME/r/etc/rar.sources -o Dir::Etc::SourceParts=/dev/null -o Dir::State=$HOME/r -o Dir::State::status=/var/lib/dpkg/status -o Dir::Cache=$HOME/r/cache -o Acquire::Languages=none -o Acquire::IndexTargets::deb::Contents-deb::DefaultEnabled=false -o APT::Sandbox::User="
time apt-get $O update; echo "status $?"
du -sh r
time apt-get $O download rar; echo "status $?"
ls -la; du -sh r
dpkg-deb -x rar_*.deb rr && find rr -type f | xargs ls -la
cat rr/usr/share/doc/rar/copyright | head -150
zcat rr/usr/share/doc/rar/changelog.Debian.gz | head -40
R
su user -c 'bash /tmp/rar.sh'
cat /usr/share/doc/7zip-rar/copyright | grep -n -i -A25 'unrar' | head -80
R=/home/user/rr/usr/bin/rar
ls -la /home/user/rr/usr/bin /home/user/rr/usr/lib 2>/dev/null
cat > /tmp/t.sh <<'T'
set -x
cd; R=$HOME/rr/usr/bin/rar
mkdir t; cd t
mkdir -p "صور" "a b"; echo hi > "صور/ملف.txt"; echo x > "a b/-x.txt"; echo y > "@list.txt"; echo z > '-o.txt'; echo s > 'star*.txt'; echo s2 > 'star2.txt'
printf 'nl' > $'new\nline.txt'
head -c 30000000 /dev/urandom > big.bin
echo '#!/bin/sh' > run.sh; chmod 755 run.sh; chmod 600 star2.txt
touch -d '2001-02-03 04:05:06' star2.txt
ln -s star2.txt link; ln -s /etc/passwd out; ln -s "صور" folderlink
ls -la --time-style=full-iso
echo "=== 7z zip aes with password from stdin"
printf 'pä ss\npä ss\n' | 7z a -tzip -mem=AES256 -p -snl -bsp1 -bso1 -bse2 -mx5 -scsUTF-8 -spd ../a.zip -- * > ../o1 2> ../e1; echo "status $?"
cat -A ../o1 | cut -c1-600 | head -60; cat ../e1
echo "=== one line of password only"
printf 'pw\n' | 7z a -t7z -mhe=on -p -snl -bsp1 ../a.7z -- * > ../o2 2>&1; echo "status $?"; cat -A ../o2 | cut -c1-300 | tail -20
printf 'pw\npw\n' | 7z a -t7z -mhe=on -p -snl -bsp1 ../b.7z -- * > ../o2 2>&1; echo "status $?"; cat -A ../o2 | cut -c1-300 | tail -20
cd ..
echo "=== list"
7z l -slt -spd a.zip < /dev/null | cat -A | head -150; echo "status $?"
echo wrong | 7z l -slt b.7z ; echo "status $?"
7z l -slt b.7z < /dev/null; echo "status $?"
echo pw | 7z l -slt -bsp0 b.7z | head -40; echo "status $?"
echo "=== extract"
mkdir x1 x2 x3 x4
echo wrong | 7z x -bsp1 -p -ox1 a.zip | cat -A | cut -c1-400 | tail -30; echo "status ${PIPESTATUS[*]}"
printf 'pä ss\n' | 7z x -bsp1 -bb1 -ox2 a.zip | cat -A | cut -c1-600 | tail -30; echo "status ${PIPESTATUS[*]}"
ls -laR --time-style=full-iso x2
printf 'pä ss\n' | 7z x -ox3 -spd a.zip -- 'star*.txt' 'صور' -o.txt '@list.txt'; echo "status $?"; find x3
printf 'pä ss\n' | 7z x -ox4 -spd a.zip -i!'صور/ملف.txt'; echo "status $?"; find x4
echo "=== list file"
printf 'star*.txt\nصور\n@list.txt\n-o.txt\n' > names; mkdir x5
printf 'pä ss\n' | 7z x -ox5 -spd -scsUTF-8 a.zip @names; find x5
printf 'pä ss\n' | 7z x -ox5 -spd -scsUTF-8 -i@names a.zip; find x5
echo "=== old names"
python3 - <<'P'
import zipfile,struct
class Z(zipfile.ZipInfo):
    def _encodeFilenameFlags(self): return self._raw, self.flag_bits & ~0x800
for enc in ('cp1256','cp720','cp437'):
    with zipfile.ZipFile(enc+'.zip','w') as z:
        for name in (('الصور/ملف التقرير.txt','الصور/خطة ١.txt'.replace('١','1')) if enc!='cp437' else ('Café/Ärger.txt',)):
            i=Z(name); i._raw=name.encode(enc); i.create_system=0
            z.writestr(i,b'hello')
P
for e in cp1256 cp720 cp437; do 7z l -slt $e.zip | grep -a '^Path' | xxd | head -20; mkdir n$e; 7z x -on$e $e.zip > /dev/null; echo "status $?"; find n$e | xxd | head; mkdir m$e; bsdtar -xf $e.zip -C m$e; echo "status $?"; find m$e | xxd | head -8; done
mkdir k1; 7z x -mcp=1256 -ok1 cp1256.zip | tail -3; find k1
mkdir k2; bsdtar -xf cp1256.zip --options zip:hdrcharset=CP1256 -C k2; find k2
raw=$(find ncp1256 -mindepth 1 -maxdepth 1 -printf '%f'); mkdir k3; 7z x -ok3 cp1256.zip -- "$raw" | tail -5; find k3 | xxd | head
echo "=== rar"
cd t
$R | head -5
printf 'pw\npw\n' | $R a -hp -r -ol -m3 -idc -- ../h.rar * > ../r1 2>&1 < <(printf 'pw\npw\n'); echo "status $?"; cat -A ../r1 | cut -c1-300 | head -40
printf 'pw\n' | $R a -p -r -ol -m3 -- ../p.rar *  > ../r2 2>&1; echo "status $?"; cat -A ../r2 | cut -c1-300 | head -40
$R a -r -ol -m3 -v8m -- ../v.rar * > ../r3 2>&1 < /dev/null; echo "status $?"; cat -A ../r3 | cut -c1-1200 | head -60
$R a -r -ol -ma4 -m3 -- ../old.rar * 2>&1 < /dev/null | tail -5
cd ..; ls -la
for f in h.rar p.rar v.part1.rar; do echo "== $f"; printf 'pw\n' | 7z l -slt $f | head -70; printf 'wrong\n' | 7z l $f | tail -12; echo "status ${PIPESTATUS[*]}"; mkdir y$f; printf 'pw\n' | 7z x -bsp1 -oy$f $f | tail -12 | cut -c1-300; echo "status ${PIPESTATUS[*]}"; ls -la --time-style=full-iso y$f; done
printf 'wrong\n' | 7z x -oyw p.rar | tail -20; echo "status ${PIPESTATUS[*]}"
7z l v.part2.rar | tail -20; mv v.part2.rar v.gone; 7z x -oyg v.part1.rar | tail -20; echo "status ${PIPESTATUS[*]}"
echo "=== tar family"
cd t; bsdtar -czf ../a.tar.gz -- *; echo "status $?"; bsdtar -cf ../a.tar.xz -J -- *;  bsdtar --zstd -cf ../a.tar.zst -- *; echo "status $?"; bsdtar -cjf ../a.tar.bz2 -- *; echo "status $?"; cd ..
bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @a.tar.gz | cat -A; echo "status ${PIPESTATUS[*]}"
bsdtar -cf - --format=mtree @- < a.tar.zst | head -20
7z l a.tar.gz | tail -8; 7z x -so a.tar.gz 2>/dev/null | 7z l -slt -si -ttar | head -60; echo "status ${PIPESTATUS[*]}"
mkdir g1 g2; bsdtar -xpf - -C g1 < a.tar.gz; echo "status $?"; ls -la --time-style=full-iso g1
mkdir g3; bsdtar -xpf - -C g3 -- 'صور' '\-o.txt' 'star\*.txt' < a.tar.gz; echo "status $?"; find g3
gzip -k -c t/big.bin > big.bin.gz; 7z l -slt big.bin.gz | tail -20; mkdir g4; 7z x -og4 big.bin.gz | tail -3; ls -la g4
xz -k -c t/run.sh > run.sh.xz; zstd -q t/run.sh -o run.sh.zst; mkdir g5; 7z x -og5 run.sh.xz | tail -3;  7z x -og5 run.sh.zst | tail -3; ls -la g5
echo "=== deb rpm"
bsdtar -tf rar_*.deb; bsdtar -xOf rar_*.deb 'data.tar*' | bsdtar -tvf - | head -5;  7z l rar_*.deb | tail -12
echo "=== split zip"
printf '' | 7z a -tzip -v8m s.zip -- t/big.bin | tail -4; ls -la s.zip*; 7z l s.zip.001 | tail -8; 
echo "=== formats"; 7z i | sed -n 1,120p
T
su user -c 'bash /tmp/t.sh'
echo "=== bwrap"
cat > /tmp/b.sh <<'B'
set -x
cd
B="bwrap --unshare-all --die-with-parent --new-session --clearenv --setenv LC_ALL C.UTF-8 --setenv PATH /usr/bin --cap-drop ALL --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --proc /proc --dev /dev --tmpfs /tmp --dir /in --ro-bind $HOME/b.7z /in/b.7z --bind $HOME/x1 /out --chdir /out"
echo pw | $B 7z l /in/b.7z | tail -4
time (echo pw | $B 7z l /in/b.7z > /dev/null)
$B sh -c 'ls -la / /in /out /home /etc; cat /proc/net/dev; id; mount'
B
su user -c 'bash /tmp/b.sh'
cp /home/user/{o1,o2,r1,r2,r3} /tmp/out/ 2>/dev/null
cp /home/user/{cp1256,cp720,cp437}.zip /tmp/out/
true
