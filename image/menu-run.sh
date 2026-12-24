#!/bin/bash
# Temporary: a small disk with the start menu of an installed system, made in Debian 13.
set -eux
truncate -s 1G menu.raw
sgdisk -n1:0:+100M -t1:ef00 -n2:0:0 -t2:8300 menu.raw
loop=$(losetup -Pf --show menu.raw)
mkfs.vfat -F32 ${loop}p1 > /dev/null; mkfs.ext4 -q ${loop}p2
apt-get update -q > /dev/null; DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends grub-efi-amd64-signed grub-efi-amd64-bin shim-signed grub2-common > /dev/null
mkdir -p /boot; mount ${loop}p2 /boot; mkdir -p /boot/efi; mount ${loop}p1 /boot/efi
mkdir -p /boot/efi/EFI/Microsoft/Boot; echo x > /boot/efi/EFI/Microsoft/Boot/bootmgfw.efi
cp -r image/config/includes.chroot/etc/grub.d/09_universal-os /etc/grub.d/; chmod +x /etc/grub.d/09_universal-os
mkdir -p /usr/share/universal-os /etc/universal-os /etc/default/grub.d; cp -r image/config/includes.chroot/usr/share/universal-os/start-menu /usr/share/universal-os/; echo '{}' > /etc/universal-os/installed.json
sh image/config/hooks/normal/2035-start-menu.hook.chroot; ls -l /etc/grub.d
for kernel in 6.12.57+deb13-amd64 6.12.48+deb13-amd64; do mkdir -p /usr/lib/modules/$kernel; echo k > /boot/vmlinuz-$kernel; echo i > /boot/initrd.img-$kernel; done
mkdir -p /boot/universal-os/2026-12-20; echo k > /boot/universal-os/2026-12-20/vmlinuz; echo i > /boot/universal-os/2026-12-20/initrd.img; echo '2026-12-20 6.12.48+deb13-amd64' > /boot/universal-os/versions
printf 'GRUB_DEFAULT=0\nGRUB_TIMEOUT_STYLE=menu\nGRUB_TIMEOUT=5\nGRUB_DISTRIBUTOR="Universal OS"\nGRUB_CMDLINE_LINUX_DEFAULT="quiet splash"\nGRUB_GFXPAYLOAD_LINUX=keep\nGRUB_DISABLE_RECOVERY=true\nGRUB_DISABLE_OS_PROBER=true\n' > /etc/default/grub.d/universal-os.cfg
[ "${TRIAL:-}" != hidden ] || sed -i 's/STYLE=menu/STYLE=hidden/; s/TIMEOUT=5/TIMEOUT=1/' /etc/default/grub.d/universal-os.cfg
grub-install --target=x86_64-efi --efi-directory=/boot/efi --no-nvram --bootloader-id=debian --uefi-secure-boot --force-extra-removable
[ "${TRIAL:-}" != yes ] || { grub-editenv /boot/grub/grubenv create; grub-editenv /boot/grub/grubenv set uos_trial=2 uos_before=2026-12-20; }
# The container has no disk under its root, so the one with the kernels stands for it.
mv /usr/sbin/grub-probe /usr/sbin/grub-probe.real
cat > /usr/sbin/grub-probe <<'END'
#!/bin/bash
args=("$@"); [ "${args[-1]}" != / ] || args[-1]=/boot
exec /usr/sbin/grub-probe.real "${args[@]}"
END
chmod +x /usr/sbin/grub-probe
grub-mkconfig -o /boot/grub/grub.cfg; grub-script-check /boot/grub/grub.cfg; cp /boot/grub/grub.cfg pictures/grub.cfg; tail -n +1 /boot/efi/EFI/*/grub.cfg | tee pictures/esp.txt
umount /boot/efi /boot; losetup -d $loop
