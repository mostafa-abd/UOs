# Moving from Windows

The goal is that nobody loses a file, and that every program has a way back. Files can move completely. Windows programs are harder, because they are tied to the registry, services, drivers and licences of one Windows installation. Most are installed again: as a Linux version, through Wine, on the web, or as another program that does the same work. Many can keep their settings, and simple ones can be tried as they are.

> **Status:** only step 1, the scanner, exists today. Everything else on this page is planned, and nothing has been tested on Universal OS yet.

## The journey

1. **Scan.** `Get-MigrationPlan.ps1` looks at the computer and writes a plan: what will move, what needs a step from you, and what cannot move. It changes nothing.
2. **Install next to Windows.** The installer shrinks the Windows partition and uses the free space. It never erases Windows first.
3. **Copy the files.** Windows is opened read-only. Every file is copied, compared by checksum, and listed in a report. A file that fails is named, never skipped in silence. Files outside the personal folders are shown too, so you can choose them.
4. **Bring over the rest.** Bookmarks, wallpaper, language, keyboard layout and Wi-Fi networks. Wi-Fi passwords are copied only if you agree.
5. **Bring the programs**, from the plan. You see each choice first and can change it:
   - **Same program, with its settings.** The Linux version is installed, and the old settings folder is copied into place.
   - **Steam games** are copied and then checked by Steam, so most of a game is not downloaded again.
   - **Try it as it is.** The folder of the program, its settings and its registry keys are copied into a private Wine space. If it does not start, the maker's installer is used instead.
6. **Confirm.** The Windows partition stays untouched until you say that everything is there. Only then does the system offer to use its space, and it asks again before it erases anything.

**To go back**, choose Windows when the computer starts. Until you confirm, removing Universal OS gives the space back to Windows.

## Run the scanner

In Windows PowerShell, from the project folder:

```powershell
powershell -ExecutionPolicy RemoteSigned -File migration\windows\Get-MigrationPlan.ps1 -OutFile "$HOME\plan.json"
```

It needs no administrator rights and no network, and writes only the file you name. Counting files stops after 45 seconds unless you change `-MaxSeconds`. `-SkipSizes` leaves the counting out.

It never reads passwords, Wi-Fi keys, cookies, browser databases, product keys, or the contents of your files, and it does not save file names. The plan does list your programs, so keep it private. For each one it says whether the settings folder is there and whether a copy is worth trying. That is a guess from the outside, not a promise.

Programs are matched with [`migration/app-map.json`](../migration/app-map.json). Each entry says where its claim comes from. A program that is not in the list is reported as "not known yet", never guessed.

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

- Windows itself, its drivers, and the settings stored in the registry
- Licences and activations of installed programs, and programs with drivers or services
- Programs that work only on Windows, such as some CAD programs and games with strict anti-cheat
- Saved passwords. Sign in again, or use the sync of your browser or password manager
- Files encrypted by Windows (EFS), unless you decrypt them first
- Files that exist only online, until they are downloaded
