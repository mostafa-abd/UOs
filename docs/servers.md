# Servers and shared folders

Files opens folders that lie on another computer. They are under **Locations** in the sidebar like a disk, so every app can open and save files on them. **Network** in the sidebar or **Go › Connect to Server** (`⌘` `K`) adds one.

## What works

| Kind                                                | Address                 | What connects it                           | Memory while connected |
| --------------------------------------------------- | ----------------------- | ------------------------------------------ | ---------------------- |
| Windows, Mac, Linux and network disks (SMB 2 and 3) | `smb://server/folder`   | The kernel                                 | None                   |
| Any computer with SSH                               | `sftp://name@server`    | sshfs, part of the system                  | 12 MB                  |
| WebDAV, such as Nextcloud                           | `https://server/folder` | rclone, a download of 16 MB the first time | 45 to 65 MB            |
| FTP and FTPS                                        | `ftp://server`          | rclone                                     | 45 to 65 MB            |
| Google Drive, OneDrive, Dropbox                     | Sign in in the browser  | rclone                                     | 45 to 65 MB            |

A server of Windows can be typed without a folder. Then Files shows which folders it has. This question also needs rclone.

Nothing of this runs while no server is connected. The place Network looks around only while it is open: Macs, Linux and most network disks answer by Bonjour, computers with Windows by WS-Discovery.

## Good to know

- Files on a server are deleted at once, because there is no Trash on it. Files asks before.
- With WebDAV, FTP and the disks of companies, a file is first written here and then sent. Files says that something is on its way, and Eject waits for it. When the connection breaks, the rest is sent the next time.
- When a server does not answer any more, Files says so after about ten seconds and stays usable.
- **Connect at Sign-In** in the menu of a server needs a remembered password.
- A search looks at a server only when it starts in a folder there.
- Google limits what all users of rclone together can ask of Google Drive. It can therefore be slow at busy hours. Documents that were written in Google Docs itself show no size there and may not open.
- SMB 1, which very old network disks need, does not work, because it is not safe.
- Not there: AFP of old Macs, NFS, iCloud Drive, SharePoint, and sharing the folders of this computer with Windows.

## Safety

- Passwords are in files in `~/.config/universal-os/servers` that only the user can read, or, without **Remember this password**, in memory until the computer turns off. [SECURITY.md](../SECURITY.md) says what that means.
- The kernel connects a folder only for root. A small helper, `universal-os-shares`, does that. It takes a server, a folder, a name and a password, checks each of them, and always connects below `/run/universal-os-shares`. It cannot be told another place or an option.
- No program with more rights and no device can come from a server. Links that lead out of it are not followed.
- A server with SSH is believed the first time. When it later shows another key, the connection is refused.
- `http://` and `ftp://` send the password so that others in the same network can read it. The window says so before you connect.

## Tests

`cargo test servers -- --ignored --nocapture` runs the test `lab` against real servers on the same computer: Samba, OpenSSH, and rclone as a server for WebDAV and FTP. It connects, copies 50 MB, renames, moves, deletes, stops the server in between and connects again. The test `around` looks for a computer in a network of its own. Both ran on GitHub with Samba 4. The whole system was also started in a virtual machine there: it connected to Samba, to SFTP and to WebDAV from the window of Files, and copied folders from Samba. The pages where Google, Microsoft and Dropbox ask for the sign-in were reached, but nobody signed in, so these three have not been tried to the end. Neither has a real computer with Windows or a real Mac.
