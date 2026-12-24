#!/usr/bin/env bash
export DEBIAN_FRONTEND=noninteractive
mkdir -p /tmp/out
sed -i 's/^Components: main$/Components: main non-free/' /etc/apt/sources.list.d/debian.sources
apt-get update -qq
apt-get install -y --no-install-recommends flatpak curl ca-certificates zstd python3 7zip 7zip-rar libarchive-tools rar xxd > /tmp/out/apt 2>&1
for p in genisoimage lcab rpm jlha-utils xorriso; do apt-get install -y --no-install-recommends $p >> /tmp/out/apt 2>&1; done
command -v genisoimage > /dev/null || { printf '#!/bin/sh\nexec xorriso -as mkisofs "$@"\n' > /usr/bin/genisoimage; chmod +x /usr/bin/genisoimage; }
tail -3 /tmp/out/apt
useradd -m user
cat > /tmp/t.sh <<'T'
exec 2>&1
cd; mkdir t; cd t
mkdir -p "صور" "a b/deep"; echo hi > "صور/ملف.txt"; echo x > "a b/-x.txt"; echo y > "@list.txt"; echo z > '-o.txt'; echo s > 'star*.txt'; echo s2 > 'star2.txt'
printf 'nl' > $'new\nline.txt'; head -c 40000000 /dev/urandom > big.bin; echo '#!/bin/sh' > run.sh; chmod 755 run.sh; chmod 600 star2.txt
touch -d '2001-02-03 04:05:06' star2.txt; ln -s star2.txt link; ln -s /etc/passwd out; ln -s "صور" folderlink; ln -s ../../../x up
echo "=== 7z zip aes"
printf 'pa ss\npa ss\n' | 7z a -tzip -mem=AES256 -p -snl -bsp1 -mx5 -spd ../a.zip -- * > ../o1; echo "status $?"; head -c 1500 ../o1 | cat -A
cd ..
echo "=== zip list"; 7z l -slt -spd a.zip < /dev/null | sed -n 1,200p; echo "status ${PIPESTATUS[*]}"
echo "=== extract"
mkdir x1 x2 x3 x4 x5
echo wrong | 7z x -bsp1 -p -ox1 a.zip | tail -30; echo "status ${PIPESTATUS[*]}"; find x1 | head
printf 'pa ss\n' | 7z x -bsp1 -ox2 a.zip | cat -A | cut -c1-900 | tail -12; echo "status ${PIPESTATUS[*]}"; ls -laR --time-style=full-iso x2
echo "--- args"; printf 'pa ss\n' | 7z x -bso0 -bsp0 -ox3 -spd a.zip -- 'star*.txt' 'صور' -o.txt '@list.txt' 'a b/-x.txt'; echo "status $?"; find x3
echo "--- list file"; printf 'star*.txt\nصور\n@list.txt\n-o.txt\n' > names
printf 'pa ss\n' | 7z x -bso0 -bsp0 -ox5 -spd -scsUTF-8 -i@names a.zip; echo "status $?"; find x5
echo "--- stdout"; printf 'pa ss\n' | 7z x -so -spd a.zip -- 'star*.txt'
echo "=== 7z code pages"
python3 - <<'P'
import zipfile
class Z(zipfile.ZipInfo):
    def _encodeFilenameFlags(self): return self._raw, self.flag_bits & ~0x800
S={'cp1256':'تقرير السنة.txt','cp720':'تقرير السنة.txt','cp864':'ab.txt','cp437':'Café Ärger.txt','cp850':'Café Ärger.txt','cp852':'Žluťoučký.txt','cp866':'Привет мир.txt','cp1251':'Привет мир.txt','cp1252':'Café – x.txt','cp932':'日本語テスト.txt','gbk':'中文测试.txt','big5':'中文測試.txt','cp949':'한국어.txt','cp1255':'שלום.txt','cp862':'שלום.txt','cp1253':'Καλημέρα.txt','cp737':'Καλημέρα.txt','cp1254':'İstanbul ğ.txt','cp857':'İstanbul ğ.txt','cp874':'สวัสดี.txt','cp1250':'Žluťoučký.txt','utf-8':'تقرير.txt'}
for enc,name in S.items():
    with zipfile.ZipFile('e-'+enc+'.zip','w') as z:
        i=Z(name); i._raw=name.encode(enc); i.create_system=0
        z.writestr(i,b'hello')
P
for e in cp1256:1256 cp720:720 cp437:437 cp850:850 cp852:852 cp866:866 cp1251:1251 cp1252:1252 cp932:932 gbk:936 big5:950 cp949:949 cp1255:1255 cp862:862 cp1253:1253 cp737:737 cp1254:1254 cp857:857 cp874:874 cp1250:1250 utf-8:65001; do f=e-${e%:*}.zip; echo "${e} | $(7z l -slt $f | grep -a '^Path' | tail -1) | $(7z l -slt -mcp=${e#*:} $f 2>&1| grep -a '^Path\|rror' | tail -1)"; done
echo "=== zip slip"
python3 - <<'P'
import zipfile,tarfile,io
with zipfile.ZipFile('evil.zip','w') as z:
    z.writestr('../../up.txt','x'); z.writestr('/abs.txt','x'); z.writestr('good.txt','x'); z.writestr('a/../../b.txt','x'); z.writestr('..\\..\\win.txt','x'); z.writestr('C:\\x\\win.txt','x')
    i=zipfile.ZipInfo('l'); i.create_system=3; i.external_attr=0o120777<<16; z.writestr(i,'/tmp'); z.writestr('l/through.txt','x')
    i=zipfile.ZipInfo('suid'); i.create_system=3; i.external_attr=0o104755<<16; z.writestr(i,'x')
    i=zipfile.ZipInfo('none'); i.create_system=3; i.external_attr=0o100000<<16; z.writestr(i,'x')
with tarfile.open('evil.tar','w') as t:
    def add(n,ty=tarfile.REGTYPE,l='',m=0o644,d=b'x'):
        i=tarfile.TarInfo(n); i.type=ty; i.linkname=l; i.mode=m; i.size=len(d) if ty==tarfile.REGTYPE else 0; t.addfile(i,io.BytesIO(d))
    add('good.txt'); add('../up.txt'); add('/abs.txt'); add('l',tarfile.SYMTYPE,'/tmp'); add('l/through.txt'); add('h',tarfile.LNKTYPE,'/etc/passwd'); add('h2',tarfile.LNKTYPE,'good.txt'); add('dev',tarfile.CHRTYPE); add('fifo',tarfile.FIFOTYPE); add('suid',m=0o4755); add('z',m=0o000); add('d',tarfile.DIRTYPE,m=0o555); add('d/in.txt')
P
mkdir ev1 ev2 ev3; 7z x -oev1 evil.zip; echo "status $?"; ls -laR ev1; bsdtar -xpf evil.tar -C ev2; echo "status $?"; ls -laR ev2; 7z l -slt evil.zip | grep -a "^Path\|^Attr\|Link"
bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @evil.tar
echo "=== 7z evil symlinks default"; mkdir ev4; 7z x -snld -oev4 evil.zip | tail -5; ls -la ev4 /tmp/through.txt; ls -la ~/..
echo "=== rar4 from libarchive"
mkdir s; for f in test_read_format_rar_unicode.rar test_read_format_rar.rar test_read_format_rar_multivolume.part0001.rar test_read_format_rar_multivolume.part0002.rar test_read_format_rar_multivolume.part0003.rar test_read_format_rar_multivolume.part0004.rar test_read_format_rar_encryption_data.rar test_read_format_rar_encryption_header.rar test_read_format_lha_header2.lzh test_read_format_cab_1.cab test_read_format_iso_joliet.iso.Z; do curl -fsS https://raw.githubusercontent.com/libarchive/libarchive/v3.7.4/libarchive/test/$f.uu -o s/$f.uu && python3 -c "
import sys,binascii
o=open(sys.argv[1][:-3],'wb')
for l in open(sys.argv[1],'rb').read().split(b'\n')[1:]:
    if l.startswith(b'end'): break
    if l.strip(): o.write(binascii.a2b_uu(l))
" s/$f.uu; done; rm s/*.uu; ls -la s
for f in s/*unicode.rar s/*rar.rar s/*0001.rar s/*data.rar s/*.lzh s/*.cab; do echo "--- $f"; echo pw | 7z l -slt $f | grep -a '^Path\|^Type\|^Size\|^Encr\|^Volu\|^Code\|^Multi\|^Attr\|^Modi\|^Folder\|rror'; mkdir s/x; echo pw| 7z x -os/x $f > s/o; echo "status $?"; tail -4 s/o; ls -laR s/x; rm -r s/x; done
echo "=== iso cab rpm"
genisoimage -quiet -J -R -o t.iso t; 7z l t.iso | tail -22; mkdir iso1; 7z x -oiso1 t.iso > /dev/null; echo "status $?"; ls -la iso1
lcab -q t/run.sh t/star2.txt t.cab; 7z l -slt t.cab | tail -20
cd /tmp; apt-get download hello > /dev/null; ls hello*; bsdtar -xOf hello*.deb 'data.tar*' | bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @- | head -5
cd; cat > h.spec <<'S'
Name: h
Version: 1
Release: 1
Summary: x
License: x
%description
x
%install
mkdir -p %{buildroot}/usr/share/h; echo hi > %{buildroot}/usr/share/h/hi.txt
%files
/usr/share/h
S
rpmbuild -bb h.spec > /dev/null 2>&1; r=$(find rpmbuild -name '*.rpm'); echo $r; bsdtar -tvf $r;  7z l $r | tail -8
echo "=== bsdtar create list, progress, password"
cd t; printf '%s\0' * | bsdtar --null -T - -cf - | tee ../n.tar | wc -c; echo "status ${PIPESTATUS[*]}"; tar -tvf ../n.tar 2>/dev/null || bsdtar -tvf ../n.tar
printf '%s\0' * | bsdtar --null -T - -cf - --options='xz:threads=0' -J > ../n.tar.xz; echo "status $?"; ls -la ../n.tar.xz; bsdtar --version; cd ..
echo "--- bsdtar on zip with password etc"; bsdtar -tf a.zip | head -3; bsdtar -tf p.rar 2>&1 | head -3
echo "--- broken tar"; head -c 20000 n.tar > broken.tar; bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @broken.tar; echo "status $?"; head -c 30000 a.zip > broken.zip; 7z l -slt broken.zip | tail; echo "status ${PIPESTATUS[*]}"; mkdir br; 7z x -obr broken.zip | tail; echo "status ${PIPESTATUS[*]}"; echo nothing > no.zip; 7z l no.zip; echo "status $?"; bsdtar -tf no.zip; echo "status $?"
echo "--- tar in cp1256"; python3 -c "
import tarfile,io
t=tarfile.open('c.tar','w',format=tarfile.USTAR_FORMAT,encoding='cp1256'); i=tarfile.TarInfo('تقرير/ملف.txt'); i.size=1; t.addfile(i,io.BytesIO(b'x')); t.close()"
bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @c.tar; mkdir ct; bsdtar -xpf c.tar -C ct; echo "status $?"; find ct | xxd; mkdir ct2; bsdtar -xpf c.tar -C ct2 --options hdrcharset=CP1256; echo "status $?"; find ct2; bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link,hdrcharset=CP1256' @c.tar; mkdir ct3;  bsdtar -xpf - -C ct3 -- $(printf '\331\337\321\355\321') < c.tar; echo "status $?"; find ct3 | xxd | head -3
echo "=== rar password"
cd t; (printf 'pä ss\npä ss\n') | rar a -hp -r -ol -m3 -idcn -- ../h.rar * | tail -3; echo "status ${PIPESTATUS[*]}"; printf 'pä ss\n' | 7z l ../h.rar | tail -4
rar a -r -ol -m5 -v8m -idcdn -@ -- ../v.rar * > ../r3 < /dev/null; echo "status $?"; head -c 900 ../r3 | cat -A; ls -la ../v*; echo "--- names from a list"; printf '%s\n' 'star*.txt' '@list.txt' '-o.txt' > /tmp/l; rar a -r -ol -scfl -- ../l.rar @/tmp/l | tail -5; 7z l ../l.rar | tail -7
echo "--- rar star"; rar a -r -ol -- ../st.rar 'star*.txt' | tail -4; mkdir -p "q"; cp 'star*.txt' star2.txt q; rar a -r -ol -- ../st2.rar 'q' '@list.txt' './-o.txt' | tail -7
rar a -k -ts+ -htb -r -ol -ow -- ../ts.rar star2.txt | tail -2
echo "--- key"; strace -V 2>/dev/null | head -1; grep -a -o 'rarreg.key\|/etc/rarreg\|/usr/lib/rarreg\|\.rarreg[a-z.]*' $(which rar) | sort | uniq -c; echo bad > ~/rarreg.key; rar | sed -n 2,3p; rm ~/rarreg.key; echo bad > ~/.rarreg.key; rar | sed -n 2,3p
cd ..
echo "=== parts missing, space"
mv v.part2.rar gone; 7z l v.part1.rar | grep -a -i 'miss\|vol\|err'; echo "status ${PIPESTATUS[*]}"
mkdir ns
echo "=== split 7z progress to disk full"
echo "=== sizes in l for zst xz gz"; for f in t/run.sh; do gzip -kc $f > r.gz; zstd -q $f -o r.zst; 7z a -txz r.xz $f > /dev/null; 7z a -tbzip2 r.bz2 $f >/dev/null; done; for f in r.gz r.zst r.xz r.bz2; do echo "- $f"; 7z l -slt $f | sed -n '/^----------/,$p'; done
printf 'x' > plain; gzip -c < plain > noname.gz; 7z l -slt noname.gz | sed -n '/^----------/,$p'
bsdtar -cf - --format=mtree --options='!all,type,size,time,mode,link' @r.gz; echo "status $?"
T
su user -c 'LC_ALL=C.UTF-8 bash /tmp/t.sh' > /tmp/out/t.txt
cat > /tmp/b.sh <<'B'
exec 2>&1
cd; mkdir -p x9 
bwrap --unshare-all --die-with-parent --new-session --clearenv --setenv LC_ALL C.UTF-8 --cap-drop ALL --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --proc /proc --dev /dev --tmpfs /tmp --size 1000000 --tmpfs /home --ro-bind t /in --bind x9 /out --chdir /in -- /usr/bin/7z a -tzip -bsp1 -spd -snl /out/x.zip -- big.bin | tail -4
for x in "" "--seccomp 9"; do :; done
echo "--- without /proc"; bwrap --unshare-all --clearenv --cap-drop ALL --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dev /dev --ro-bind t /in --bind x9 /out --chdir /in -- /usr/bin/7z l /out/x.zip | tail -3
echo "--- kill"; bwrap --unshare-all --die-with-parent --new-session --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --proc /proc --dev /dev --ro-bind t /in --bind x9 /out --chdir /in -- /usr/bin/7z a -mx9 -t7z /out/y.7z -- big.bin > /dev/null & p=$!; sleep 1; kill -9 $p; sleep .3; ps aux | grep -c '[/]usr/bin/7z a'; ls x9
sysctl kernel.unprivileged_userns_clone user.max_user_namespaces
B
su user -c 'LC_ALL=C.UTF-8 bash /tmp/b.sh' > /tmp/out/b.txt
wc /tmp/out/*
