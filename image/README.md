# Image

The first image of Universal OS that starts on a computer. It is a small Debian 13 for 64-bit PCs, made with live-build. The result is one ISO file for a USB stick, a disc or a virtual computer, with a BIOS or with UEFI.

The first image was built on 22 December 2026. It was started in a virtual computer with 1.5 GB of memory, with a BIOS and with UEFI. It has not been started on a real computer yet. The file has 570 MB, and the system uses about 410 MB of memory with the desktop open.

## What is inside

| Part     | Choice                                                                                              |
| -------- | --------------------------------------------------------------------------------------------------- |
| Start    | A picture of the letter U that becomes "Universal OS" (Plymouth), then straight to the desktop      |
| Desktop  | labwc, a small Wayland compositor. It draws with the processor when there is no usable graphics     |
| Shell    | The web prototype, one local page shown by Chromium. A native shell takes its place later           |
| Memory   | Swap is compressed and stays in memory (zram)                                                       |
| Security | AppArmor on, firewall closed for incoming connections, no SSH server, root locked, nothing reported |
| Updates  | The security source of Debian is set                                                                |

Chromium is used because it gets security updates in Debian 13 and supports all the CSS of the shell. It runs with its sandbox on, may open only the page of the shell, and reports nothing.

## Build

Use Ubuntu 26.04 or Debian 13. In Windows, use WSL 2. The build downloads about 400 MB. Its folder grows to 3 GB, and the script asks for 8 GB to be safe. The first build took about 15 minutes with a processor from 2011.

```sh
npm ci && npm run build   # in the main folder: makes dist/universal-os.html
cd image
./build.sh --check        # tells what is missing and how to install it
sudo ./build.sh           # makes out/universal-os-amd64.hybrid.iso
```

The page can also be built in Windows before the image is built in WSL.

Ubuntu has an old version of live-build that cannot make images for UEFI. The script asks for the package of Debian 13 and prints the commands to install it.

The work folder is `/var/tmp/universal-os-build`. Choose another one with `sudo env WORK=/folder ./build.sh`. It has to be on the disk of Linux, not under `/mnt/c`. Delete it to start from nothing.

## Try it

```sh
./test-qemu.sh            # BIOS
./test-qemu.sh --uefi     # UEFI
```

Both start a virtual computer with 2 GB of memory, 2 processors and no 3D graphics.

- **Safe graphics**: with UEFI, press Esc in the first second for the menu. With a BIOS, hold Shift during the start and type `safe`.
- **Text console**: Ctrl Alt F2. Ctrl Alt F1 goes back to the desktop.
- **Desktop hangs**: Ctrl Alt Backspace starts it again.
- **Turn off**: press the power button of the computer.

## Measure

In the text console, run `universal-os-measure`. It is a copy of `measure.sh` and prints the time of the start, the memory and disk in use, and the running services.

`./test-qemu.sh --measure` does the same without a window and prints the result.

Times from a virtual computer count only when it can use `/dev/kvm`. Without it the processor is emulated and everything is many times slower. The time to compare with the goal of 5 seconds comes from a real computer, and has to be taken from the power button, because the firmware and the boot loader are not in the numbers of the system.

## Files

| Path                      | Use                                                    |
| ------------------------- | ------------------------------------------------------ |
| `auto/config`             | Options of live-build                                  |
| `config/package-lists/`   | Packages                                               |
| `config/hooks/normal/`    | Steps that run inside the new system during the build  |
| `config/includes.chroot/` | Files copied into the system as they are               |
| `config/bootloaders/`     | Start menus for BIOS (`isolinux`) and UEFI (`grub-pc`) |

## Limits of this first image

- It is a live system: it runs from the medium and forgets everything at shutdown. There is no installer.
- Shut Down in the shell only darkens the screen. The page cannot reach the system yet.
- Only wired networks. There are no files for Wi-Fi or NVIDIA graphics.
- No sound.
- The clock shows UTC, because there is no question about the place yet.
- The window of the shell is white for a moment before the page is drawn.
- A person at the computer can change the start options, as with every live system.
- To start quickly, the start-up image has only the drivers for common computers. If the medium is not found, set `MODULES=most` in `config/includes.chroot/etc/initramfs-tools/conf.d/universal-os`.
