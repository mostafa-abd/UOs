#!/usr/bin/env bash
export DEBIAN_FRONTEND=noninteractive
mkdir -p /tmp/out
sed -i 's/^Components: main$/Components: main non-free/' /etc/apt/sources.list.d/debian.sources
apt-get update -qq
apt-get install -y --no-install-recommends flatpak curl ca-certificates zstd python3 7zip 7zip-rar libarchive-tools rar xxd procps tzdata > /tmp/out/apt 2>&1
useradd -m user
cat > /tmp/t.sh <<'T'
exec 2>&1
cd; mkdir t; cd t; Z=/usr/lib/7zip/7z; ls -la /usr/lib/7zip /usr/bin/7z*; cat /usr/bin/7z
mkdir -p "صور" "a b/deep"; echo hi > "صور/ملف.txt"; echo x > "a b/-x.txt"; echo y > "@list.txt"; echo z > '-o.txt'; echo s > 'star*.txt'; echo s2 > 'star2.txt'; echo hid > .hidden; mkdir .hiddendir; echo h > .hiddendir/x; echo no > noread; chmod 0 noread
head -c 40000000 /dev/urandom > big.bin; echo '#!/bin/sh' > run.sh; chmod 755 run.sh; ln -s star2.txt link; ln -s /etc/passwd out; ln -s ../../../x up
cd ..; mkdir o
box() { bwrap --unshare-all --die-with-parent --new-session --clearenv --setenv LC_ALL C.UTF-8 --setenv TZ Africa/Cairo --setenv HOME /tmp --cap-drop ALL --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --proc /proc --dev /dev --size 1000000 --tmpfs /tmp "$@"; }
items() { for f in "$@"; do printf '%s\0' --ro-bind "t/$f" "/in/$f"; done; }
echo "=== 7z a without names, bound items"
printf '%s\0' --ro-bind 't/star*.txt' '/in/star*.txt' --ro-bind t/-o.txt /in/-o.txt --ro-bind t/@list.txt /in/@list.txt --ro-bind t/.hidden /in/.hidden --ro-bind 't/a b' '/in/a b' --ro-bind t/noread /in/noread --ro-bind t/صور /in/صور > args
box --args 9 --bind o /out --chdir /in -- $Z a -tzip -spd -snl -bsp1 -bso0 /out/x.zip 9< args; echo "status $?"; $Z l o/x.zip | tail -14
box --args 9 --bind o /out --chdir /in -- $Z a -t7z -spd -snl -bsp0 -bso0 /out/x.7z 9< args; echo "status $?"; $Z l o/x.7z | tail -14
echo "--- rar"; box --args 9 --bind o /out --ro-bind /usr/bin/rar /rar --chdir /in -- /rar a -r -ol -idcdn -m3 -- /out/x.rar 9< args; echo "status $?"; $Z l o/x.rar | tail -14
echo "--- tar"; printf '%s\0' 'star*.txt' -o.txt @list.txt .hidden 'a b' noread صور > n; box --args 9 --chdir /in -- /usr/bin/bsdtar --null -T - -cf - 9< args < n > o/x.tar; echo "status $?"; bsdtar -tvf o/x.tar; gzip -nc o/x.tar > o/x.tar.gz
cat o/x.tar | box --bind o /out -- $Z a -txz -si -bso0 -bsp0 /out/y.tar.xz; echo "status $?"; bsdtar -tf o/y.tar.xz | head -3
cat o/x.tar | box -- $Z a -txz -si -so -bsp0 -an | bsdtar -tf - | head -2
echo "=== times"; python3 - <<'P'
import zipfile
z=zipfile.ZipFile('d.zip','w'); i=zipfile.ZipInfo('dos.txt',(2020,7,1,12,0,0)); z.writestr(i,'x'); z.close()
P
box --ro-bind d.zip /in/d.zip -- $Z l -slt /in/d.zip | grep Modi; mkdir d; box --ro-bind d.zip /in/d.zip --bind d /out -- $Z x -o/out -bso0 -bsp0 /in/d.zip; TZ=Africa/Cairo ls -la --time-style=full-iso d; date
echo "=== links with -snld"
box --ro-bind t /in --bind o /out --chdir /in -- $Z a -tzip -snl -bso0 -bsp0 /out/l.zip link out up star2.txt; for s in -snld -snld20 -snl ""; do rm -rf q; mkdir q; box --ro-bind o/l.zip /in/l.zip --bind q /out -- $Z x -bso0 -bsp0 $s -o/out /in/l.zip; echo "$s status $?"; ls -la q | tail -n +4; done
box --ro-bind t /in --bind o /out --ro-bind /usr/bin/rar /rar --chdir /in -- /rar a -ol -idcdpn /out/l.rar link out up star2.txt;  for s in -snld -snld20; do rm -rf q; mkdir q; box --ro-bind o/l.rar /in/l.rar --bind q /out -- $Z x -bso0 -bsp0 $s -o/out /in/l.rar; echo "$s status $?"; ls -la q | tail -n +4; done
echo "=== raw names in tar"
python3 -c "
import tarfile,io
t=tarfile.open('c.tar','w',format=tarfile.USTAR_FORMAT,encoding='cp1256')
for n in ('تقرير/ملف.txt','تقرير/ب.txt','صور/ج.txt'):
    i=tarfile.TarInfo(n); i.size=1; t.addfile(i,io.BytesIO(b'x'))
t.close()"
N=$(printf 'تقرير' | iconv -t cp1256); for l in C.UTF-8 C POSIX; do rm -rf q; mkdir q; LC_ALL=$l bsdtar -xpf - -C q -- "$N" < c.tar; echo "$l status $?"; find q | xxd | head -4; done
for l in C; do LC_ALL=$l bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @o/x.tar | tail -4;  rm -rf q; mkdir q; LC_ALL=C bsdtar -xpf o/x.tar -C q; echo "C status $?"; find q | head; done
echo "=== utf8 flag"; python3 - <<'P'
import zipfile
z=zipfile.ZipFile('u.zip','w'); z.writestr('Café.txt','x'); z.writestr('plain.txt','x'); z.close()
P
$Z l -slt u.zip | grep -a "^Path\|^Char"; $Z l -slt o/x.zip | grep -a "^Path\|^Char"
echo "=== comment"; python3 - <<'P'
import zipfile
z=zipfile.ZipFile('m.zip','w'); i=zipfile.ZipInfo('a.txt'); i.comment=b'one\n}\n\nPath = evil\nSize = 3\n'; z.writestr(i,'x'); z.writestr('b.txt','y'); z.comment=b'hello\n----------\nPath = bad'; z.close()
P
$Z l -slt m.zip
echo "=== test one"; printf 'pw\npw\n' | $Z a -tzip -mem=AES256 -p -bso0 -bsp0 p.zip t/star2.txt; printf 'pw\n' | $Z a -mhe=on -t7z -p -bso0 -bsp0 p.7z t/star2.txt; for p in pw no; do echo $p | $Z t -spd -bso0 -bsp0 p.zip -- star2.txt; echo "status $?"; done; echo "--- too many passwords, empty"; printf '\n' | $Z x -oq2 p.zip | tail -5
echo "=== rar docs"; zcat -f /usr/share/doc/rar/rar.txt* | grep -n -i -B2 -A12 'rarreg'; zcat -f /usr/share/doc/rar/order.htm* | sed 's/<[^>]*>//g' | grep -v '^\s*$' | head -30
echo "=== disk full"; box --size 5000000 --tmpfs /out --ro-bind t /in --chdir /in -- $Z a -tzip -bso0 -bsp0 /out/x.zip big.bin; echo "status $?"; box --size 5000000 --tmpfs /out --ro-bind o/x.7z /in/x.7z --ro-bind t/big.bin /in/big.bin --chdir /in -- $Z x -o/out /in/x.7z -bso0 -bsp0; echo "status $?"
echo "=== kill"; box --ro-bind t /in --bind o /out --chdir /in -- $Z a -mx9 -t7z -bso0 -bsp0 /out/k.7z big.bin & sleep .1; pgrep -P $! ; p=$(pgrep -f 'bwrap --unshare' | head -1); sleep .6; kill -9 $p; sleep .3; ps aux | grep '[7]z a'; ls o
sysctl kernel.unprivileged_userns_clone user.max_user_namespaces
echo "=== memory"; for m in "-mx5" "-mx9" "-mx9 -md=64m -mmt=2" "-mx5 -mmt=2" "-mx1"; do /usr/bin/python3 - $m <<'P'
import resource,subprocess,sys,time
t=time.time(); subprocess.run(['/usr/lib/7zip/7z','a','-t7z','-bso0','-bsp0',*sys.argv[1:],'/tmp/mem.7z','t/big.bin','/usr/lib/x86_64-linux-gnu']); print(sys.argv[1:],resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss//1024,'MB',round(time.time()-t,1),'s')
P
rm -f /tmp/mem.7z; done; du -sh /usr/lib/x86_64-linux-gnu
T
su user -c 'LC_ALL=C.UTF-8 bash /tmp/t.sh' > /tmp/out/t.txt
