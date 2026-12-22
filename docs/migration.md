# Moving from Windows

The goal is that nobody loses a file, and that every program has a way back. Files can move completely, and programs move together with their data.

Windows programs are harder than files, because they are tied to the registry, services, drivers and licences of one Windows installation. So there are three ways, from the lightest to the most complete: the Linux version with the old data, the Windows program itself with its data, or the whole old Windows.

> **Status:** the scanner and the copy tool work on Windows, and the restore tool puts the copy in place. They were tried with made-up data on Windows only. No copied program has been started on Universal OS yet. The rest of this page is planned.

## The journey

1. **Scan.** `Get-MigrationPlan.ps1` looks at the computer and writes a plan: what will move, what needs a step from you, and what cannot move. It changes nothing.
2. **Install next to Windows.** The installer shrinks the Windows partition and uses the free space. It never erases Windows first.
3. **Copy the files.** Windows is opened read-only. Every file is copied, compared by checksum, and listed in a report. A file that fails is named, never skipped in silence. Files outside the personal folders are shown too, so you can choose them.
4. **Bring over the rest.** Bookmarks, wallpaper, language, keyboard layout and Wi-Fi networks. Wi-Fi passwords are copied only if you agree.
5. **Bring the programs with their data**, from the plan. You see each choice first and can change it:
   - **Linux version, with the old data.** The data is put where the new version looks for it.
   - **The Windows program itself, with its data.** The program, its data and its registry keys keep their folders in a private Wine space. If it does not start, the maker's installer is used, and the data stays.
   - **The whole old Windows**, on a strong computer: it starts inside the Windows space, with every program and login as it was.
   - **Steam games** are copied and then checked by Steam, so most of a game is not downloaded again.
6. **Confirm.** The Windows partition stays untouched until you say that everything is there. Only then does the system offer to use its space, and it asks again before it erases anything.

**To go back**, choose Windows when the computer starts. Until you confirm, removing Universal OS gives the space back to Windows.

## Run the scanner

In Windows PowerShell, from the project folder:

```powershell
powershell -ExecutionPolicy RemoteSigned -File migration\windows\Get-MigrationPlan.ps1 -OutFile "$HOME\plan.json"
```

It needs no administrator rights and no network, and writes only the file you name. Counting files stops after 45 seconds unless you change `-MaxSeconds`. `-SkipSizes` leaves the counting out.

It never reads passwords, Wi-Fi keys, cookies, browser databases, product keys, or the contents of your files, and it does not save file names. The plan does list your programs, so keep it private. For each one it says which data was found, whether you have to sign in again, and whether a copy of the program is worth trying. That is a guess from the outside, not a promise.

Programs are matched with [`migration/app-map.json`](../migration/app-map.json). Each entry says where its claims come from. A program that is not in the list is reported as "not known yet", never guessed.

## Copy programs with their data

First see what would be copied. This copies nothing:

```powershell
powershell -ExecutionPolicy RemoteSigned -File migration\windows\Copy-Programs.ps1 -List
```

Then close the programs and copy the ones you want to a new folder, best on another drive:

```powershell
powershell -ExecutionPolicy RemoteSigned -Command "migration\windows\Copy-Programs.ps1 -Program 'Telegram*','VLC*' -To E:\move"
```

- For known programs the list says where the data is. For others the tool looks for folders with the name of the program and marks them as a guess.
- A program that is running is refused, because its data may be half written.
- Every file is read again after the copy and compared by checksum. What could not be copied is named at the end.
- Nothing on the Windows computer is changed.

**The folder can open your accounts.** Whoever has it can read your chats. Keep it on an encrypted drive and delete it after the move.

On the new system, compare the files and put them in place:

```sh
node migration/restore.mjs /media/you/move --check
node migration/restore.mjs /media/you/move
```

What is already there is moved aside, never overwritten.

### What comes back signed in

| Program                                 | What comes along                                                                                   |
| --------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Firefox, Thunderbird                    | The whole profile, with saved passwords                                                            |
| Telegram                                | The account. Do not use the old and the new copy at the same time                                  |
| Chrome, Edge, Brave                     | Bookmarks and history. Windows locks the passwords, so turn on sync or export them to a file first |
| Discord, Slack, Spotify, Zoom, WhatsApp | You sign in again, and what is kept on their servers comes back                                    |

These claims come from the makers' pages and source code, and some from forums. `app-map.json` names the source of each.

## Cases to handle

| Case                                | What happens                                                                                                            |
| ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| BitLocker is on                     | You save the recovery key first. The partition is not resized until Windows has unlocked it or suspended the protection |
| OneDrive files that are only online | The scanner counts them apart. Download them in Windows first, or they stay in OneDrive                                 |
| The disk is full                    | The files go to another drive, or you free some space. The scanner uses 40 GB for the system, which is a first estimate |
| MBR disks                           | They allow four main partitions. If all are used, the installer stops and explains, and does not convert the disk       |
| Windows is asleep, not shut down    | Fast Startup leaves the partition in use. It needs a full shutdown before the copy                                      |
| Other users of the computer         | The scanner sees only the user who runs it. Each person needs a plan                                                    |

## What cannot move

- Hardware drivers of Windows
- Licences and activations of installed programs, and programs with drivers or services
- Programs that work only on Windows, such as some CAD programs and games with strict anti-cheat
- Logins that Windows encrypts for one computer, unless the whole old Windows moves. Sign in again, or use the sync of your browser or password manager
- Files encrypted by Windows (EFS), unless you decrypt them first
- Files that exist only online, until they are downloaded
