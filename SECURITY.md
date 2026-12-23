# Security policy

The project has no supported release yet. The image is for tests only. The live system has no password.

A system installed on a disk has a password, disk encryption and updates. This part is new and has not been reviewed by others, so do not trust it with important data yet. Known limits:

- `/boot` is not encrypted. Somebody who has the computer in their hands twice could change it in between and learn the password. Secure Boot does not prevent this, because the start image (initramfs) is not signed.
- The lock of the screen is drawn by the desktop. A window that an app opens while the screen is locked can be seen for a moment.
- There is no key to recover an encrypted disk. Without the password the files are lost.
- The screen does not lock by itself after some time.

Known limits of Windows programs, which run in a space of their own and do not see the files of the user:

- They use the older X11 screen, so they can see windows and keys of other X11 programs that are open at the same time.
- They can always use the network.

Known limits of Android apps. Until the user sets up Android, nothing of it runs:

- Android runs in a container without a user namespace: root in Android is root for the kernel, with fewer rights. The AppArmor profiles of Waydroid only write notes, so they are off. An app that breaks out of Android itself is therefore more dangerous than one that breaks out of a Flatpak.
- The container has the whole Wayland connection of the desktop, through which it could also see the screen, and the devices for cameras and graphics.
- Google Play and Android come from the servers of the Waydroid project over HTTPS, with checksums from the same server and no separate signature.
- Android gets newer versions only when the user asks for them in the Store.
- Waydroid comes from trixie-backports, which the security team of Debian does not look after.

Please do not describe a vulnerability in a public issue. Open the repository's **Security** tab and choose **Report a vulnerability**. If that option is missing, open an issue that only asks for a private contact, without any details.

Include what you did, what happened, and which version or commit you used.
