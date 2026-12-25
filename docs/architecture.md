# Architecture

## The operating system

[The image](../image/README.md) starts all of this, and the installer puts it on a disk. Each part below says what was tried and where. The choices serve the [goals](goals.md), which also list what can be promised and what cannot.

| Layer        | Choice                    | Why                                                                            |
| ------------ | ------------------------- | ------------------------------------------------------------------------------ |
| Base         | Debian 13, minimal        | Stable, wide hardware support, long security updates                           |
| Compositor   | labwc (Wayland)           | Small, and works without a graphics card                                       |
| Desktop      | A page in Brave           | Drawn by the browser that is there anyway, so it needs no toolkit of its own   |
| Bridge       | Rust, one static program  | Memory safety. The page reaches the computer only through its list of requests |
| Linux apps   | Flatpak and Flathub       | Each app has its own files and says which rights it wants                      |
| Windows apps | Wine                      | Runs apps on the same kernel, without a virtual machine                        |
| Android apps | Waydroid                  | Runs Android in a container on the same kernel                                 |
| Security     | AppArmor, nftables, LUKS2 | Apps are limited, nobody comes in from the network, and the disk is encrypted  |
| Memory       | zram                      | Compressed swap for computers with little memory                               |
| Updates      | btrfs snapshots           | A failed update does not break the computer                                    |

A desktop without a browser below it, in Rust and GTK 4, is [planned](roadmap.md).

### Limits we accept

- No compatibility layer runs every app, so the Store shows a rating for each one. [Running every app](compatibility.md) has the details.
- Wine and the Android container run only while one of their apps is open. The first app therefore takes longer to start.
- An app with a license that does not fit ours, such as LibreOffice, stays a separate program and is never built into the system. The programs of [Office](office.md) are a package of their own too, with their own licenses.

## The shell

The desktop in `shell/` is plain HTML, CSS and JavaScript modules. In the image it works with the real computer. Opened in any browser, it shows samples, which is how the design is tried.

```
index.html
└── src/main.js            starts every module and links them
    ├── core/              no knowledge of the shell
    ├── data/ and art/     content and drawings
    ├── shell/             the desktop itself
    └── apps/              what goes inside windows
```

### Actions

Markup never has inline listeners. A clickable element carries `data-action` and `data-value`, and one listener in `core/actions.js` finds the handler that a module registered under that name.

### Preferences

`core/prefs.js` holds every saved choice. `setPref()` saves and then notifies `main.js`, which redraws what changed. Sliders are the exception: they update a CSS variable and do not rebuild the page while they move.

### Windows

`shell/windows.js` owns position, order and focus. It asks an app for a view, `{ title, sidebar, middle, tools, body, footer }`, and draws the frame around it, so every window looks and behaves the same.

Mission Control, Stage Manager and Show Desktop do not move windows themselves. Each adds a function to `poses` that returns a transform for a window, or nothing. `repose()` then animates every window to its pose, so the features cannot fight over a window.

### Desktops

`shell/spaces.js` holds the row of desktops as plain data. A full screen window gets a desktop of its own. During a slide, `shell/scene.js` draws a second wallpaper next to the first, and one spring moves both together with their windows.

### Pictures of windows

`core/snapshot.js` turns a window into a picture, which the genie effect, the dock shelf and the thumbnails use. It is taken when the pointer reaches the window buttons, so that minimizing starts at once.

### The bridge

In the image, the page is shown by [Brave](brave.md), and `system/` is the program around it. It starts Brave as its child and talks to it through a pipe, so there is no port that another program could connect to. The page gets an object called `host` with two functions: `call(name, ...values)` asks for something, and `on(event, listener)` hears news. Every request is in one list in `system/src/main.rs`. All else is refused.

- Values are checked in Rust and passed to other programs one by one, never through a command line. Paths outside the home folder are refused.
- Only the page of the shell gets `host`. When another page is shown in its place, the bridge ends the session.
- The page may run only its own script. The build writes the script's fingerprint into the page.

`core/system.js` is the only module that knows about `host`. Without it, the shell shows samples.

### Disks that are plugged in

`system/src/disks.rs` hears from the kernel about new disks and asks udisks2 to mount them, never while the screen is locked. Only disks that can be pulled out are shown, and never a drive that the system uses. No program starts from such a disk, and links on it lead nowhere. The page names files on them as `/disk:3/folder/file`. The number is never used again, and every path is checked after its links were followed. `carry.rs` copies between disks: nothing is replaced, half a copy is removed, and an original is deleted only after its copy was written.

### Phones and other computers

`system/src/phone/` finds and links other devices, and carries files, messages and calls. All of it runs in a second process, which starts when a device is linked or the app Phone is open, and which can reach only its own folder. Doors in the firewall are opened by a helper, two minutes at a time. [phone.md](phone.md) has the details.

### Text files

`system/src/text.rs` opens and saves text for Text Editor, with the same checks for paths as Files. A file is never written in place: the new text goes to a file beside it, which gets the owner, rights and attributes of the old one and then takes its name. The page gets a mark of the content with each file and sends it back when it saves. If the file has another mark by then, nothing is written and the app asks. Unsaved text is kept in `~/.local/share/universal-os/text-editor` until it is saved or thrown away.

### Aliases and launchers

An alias is a symbolic link and an app on the desktop is a `.desktop` file, both made by `system/src/alias.rs`, so other programs understand them. The shell never runs the command in a `.desktop` file. It reads which app the file stands for, and opens that app itself when it is installed. A file that no installed app belongs to is shown as a plain file.

The places of icons on the desktop are kept for each size of the screen (`shell/src/data/desktop-places.js`). An icon that would be outside of the screen comes back into view, and its old place counts again when the old screen is back.

### Default apps

`system/src/defaults.rs` decides which app opens a file or a link, by the same rules as GLib and `xdg-open`: first `mimeapps.list` of the user, then the one of the system, then any app whose entry names the type. Choices are written to `~/.config/mimeapps.list`, so all other programs follow them too. `xdg-open` is a small script of ours in `/usr/local/bin` that hands over to `gio open`, because the one of Debian finds no type without more packages and then opens files in the browser. The terminal is kept in `~/.config/xdg-terminals.list`.

The apps of the shell have entries as well, `universal-os-*.desktop`. They start `bridge --open <file or link>`, which passes it to the running bridge through a socket that only the user can reach (`handover.rs`). There it is checked: only files that Files can show, only a few kinds of links, and only names that an app can have. While the screen is locked it waits.

- **Windows programs** see only their own space. `wine/given.rs` puts a copy of the file into it and writes back what the program saves. When the file was changed from somewhere else too, both versions stay.
- **Android apps** can be given links, but Android has no way to the files of the user.

### The player

`mpv` plays films and songs. It comes from Debian as it is, and the scripts in `player/` draw the whole window on top of the picture: the buttons of the window, the controls, the panes and the menus. Nothing of the page is needed for it, so a film costs no second browser.

- `main.lua` puts the parts together. `lib/` draws and knows no film, `parts/` changes what mpv does, and `views/` is what can be seen. `actions.lua` lists everything the player can do, with its keys. The keys, its menus and the menu bar of the shell all use that list.
- `system/src/player.rs` starts mpv and talks to it on a socket in the folder of the session. The page can ask for files of the user, for an action by its name, for a time and for a volume, and never for a command of mpv.
- **Music** in the shell is the library. Its songs play in the same program, without a window, and go on when Music is closed. The button beside the song opens the window with the cover, the lyrics and the equalizer. Ten minutes after the last sound the program ends.
- `playing.rs` hears over D-Bus (MPRIS) what plays in the browser and other apps. Control Center and the keys for music go to our player first, then to the app that played last.
- Where the graphics card cannot help, mpv hands its pictures to the compositor without OpenGL (`wlshm`), and colors, sharpness and HDR become filters of FFmpeg.
- On top and in the corner are matters of labwc. The player presses keys that no keyboard has, and `rc.xml` answers them for its window only.
- The picture follows the sound, so a sound card that hangs would stop every film. After three seconds without progress the player goes on without sound and says so.
- `yt-dlp` is not in the image. The player fetches it from its makers when the user asks for it, and checks it against their list of checksums. That list comes from the same place, so it finds broken downloads and not a break-in there.

`lua5.2 player/tests/all.lua` tries the parts without mpv, and `python3 player/tests/live.py` runs every action in mpv without a screen.

### Removing apps

`apps.weigh`, `wine.weigh` and `web.weigh` count what belongs to an app before the question is shown. A file with several names counts once, and links are not followed.

- **Linux:** the app is ended first, because an open one would write its data anew. After the app and its data, `traces.rs` deletes its extra rights, its entries among the default apps and the start entries, and Flatpak drops the parts that no other app needs.
- **Windows:** the whole space of the program goes. When the documents in it are kept, they move to a new folder in Documents first, and if one of them cannot be moved, nothing is deleted. Wine can leave with the last program.
- **Web:** each web app has a profile of its own in Brave (`web_apps.rs`), named `app-` and its id. A profile cannot be deleted while Brave is open, so a note is left, and the profile goes as soon as Brave is closed. A link to another site opens in the profile of the web app it was in.

### Cleaner

`clean.look` only counts. `clean.start` deletes what the page names, and works out the files itself: caches of apps that are closed, temporary files in spaces where nothing runs, parts that no app needs, data without an app, and the Trash. An install that stops halfway leaves such parts behind, and Flatpak itself says which ones they are. While an install runs they are neither counted nor removed, because its app may still need them. Prepared fonts and shaders stay, because apps would start slower without them. What was freed is the difference in free room on the disk before and after.

### Activity

`system/src/processes.rs` reads `/proc` when the page asks, which is every three seconds while the window of Activity can be seen. It returns counters that only grow, and the page works out the use between two looks. The memory of a process is what belongs to it alone, in memory or in swap, so shared memory is not counted several times. A process is ended only if it belongs to the user, is not a part of the desktop, and still has the start time that the list showed.

### Monitor

`system/src/monitor.rs` reads the values for the monitor in the menu bar. One thread keeps a few files of `/proc` and `/sys` open, reads them again every 1, 2 or 5 seconds and sends one event, `monitor`, with everything that was asked for. There is no thread while the monitor is off, and it sleeps while the displays are off or the screen is locked. `monitor.sources` says what the computer can tell. The use of the graphics comes from its driver, and where the driver does not tell it, System Settings shows the reason instead of a switch. The page (`shell/src/shell/monitor.js`) remembers the last five minutes for the graphs. It asks for the list of programs only while the panel is open.

### Archives

`system/src/archives/` opens, extracts and makes archives. It has no code of its own for the formats: 7-Zip and bsdtar from Debian do the work, `look.rs` finds the kind by the first bytes of the file, and each of the two gets the formats that it is better at.

- **The room.** `room.rs` runs every tool with bubblewrap: no network, no rights, no other files than the archive (which can only be read) and the folder for the result. The tools never get a password as an argument, because every program can read those.
- **Taking out.** `out.rs` lets the tool write into a hidden folder next to the target. Links that lead out of it, devices and rights that nobody should get are removed there. Only then do the items move to their place, under a free name. A stopped job leaves nothing.
- **Names.** Old ZIP files do not say how their names are written. `names.rs` guesses from the letters and the languages of the user, and the window has a menu to choose another way.
- **Making.** `make.rs` writes next to the target under a hidden name, and the archive gets its name when it is complete. 7-Zip may use a quarter of the memory.
- **RAR.** Everybody may open RAR files, but only the program of their makers can make them, and its licence does not let us put it into the image. `rar.rs` gets it from Debian when the user asks for it, for this user alone. apt checks the signature. It is a trial of 40 days, and then it needs a key that the user buys.

Long work sends the event `archive` with a percentage, and `archives.stop` ends it. Archives are opened by `archives:open` with a path, also from other apps, through `universal-os-archives.desktop`.

### Helpers with more rights

The desktop, the bridge and all apps run as the user, without any way to become root. Four small programs do what needs root. systemd starts each one when the bridge opens its socket, which only the user of the desktop may open.

| Program                  | Where                | What it does                                                                                                 |
| ------------------------ | -------------------- | ------------------------------------------------------------------------------------------------------------ |
| `universal-os-installer` | Only the live system | Lists the disks and installs                                                                                 |
| `universal-os-keeper`    | Only installed       | Checks and changes the password and the recovery key, locks the screen, updates, goes back, installs drivers |
| `universal-os-android`   | Both                 | Sets up Android, starts, stops and removes it, and installs its apps                                         |
| `universal-os-doors`     | Both                 | Opens named doors of the firewall for two minutes, for linked devices                                        |

A request is one line of JSON, and news and the answer come back as lines. The bridge only passes them on, and the helper checks everything again. A password goes only through these sockets and through the input of other programs. It is never in a command, a file on a disk or a log.

### Installing

1. The disk is chosen by a name that stays the same, its size, and a mark of its partition table. All three are checked again right before the first change. If anything differs, nothing is written.
2. The plan is worked out first, as plain data in `plan.rs`, with tests. Only `install.rs` starts programs that write.
3. The files come from the compressed system on the medium. Then the copy gets its own user, name, keys and start menu.

| Partition | Size     | What                                                                |
| --------- | -------- | ------------------------------------------------------------------- |
| 1         | 1 MB     | Start with a BIOS                                                   |
| 2         | 512 MB   | EFI, start with UEFI. Next to Windows, its own one is used          |
| 3         | 1 GB     | `/boot`, ext4, not encrypted                                        |
| 4         | the rest | LUKS2 with Argon2id, in it btrfs with `@`, `@home` and `@snapshots` |

`/boot` is open, so GRUB never needs the password, and it can be asked with the picture of the start. One guess of the password needs 256 MB of memory. That is little enough for a computer with 1 GB.

The menu of the start is made by `/etc/grub.d/09_universal-os` alone, and the scripts of Debian beside it are turned off (`setup.d/2035-start-menu`). With Secure Boot GRUB takes only programs and fonts that Debian signed, but any picture. So `scripts/start-menu.mjs` draws the names of the first page as pictures, and the second page uses the font of GRUB.

### Password and lock

- The password of the user is also the one of the disk. A change adds the new one to the disk, sets it for the user, and only then removes the old one.
- The older versions of the system in the start menu get the new password too. None of them opens with the old one.
- An encrypted disk also has a recovery key in a slot of its own (`recovery_key.rs`, `luks.rs`). A mark in the header of the disk says which slot it is, and since when. Its slot is quick to check, because nobody can guess 128 random bits.
- `/etc/crypttab` names `usr/lib/universal-os/unlock`, which asks at the start. It takes the key with or without dashes and capitals, and passes a password on as it was typed.
- With the key, the keeper sets a new password for the disk, the user and the older versions, also on a locked screen. Wrong keys count like wrong passwords.
- Something new always opens the disk before something old stops. After a change, only the new password and the recovery key are left, also if somebody had added another password by hand.
- After three wrong passwords there is a wait, up to a minute.
- With an encrypted disk the desktop opens right after the start, because the password was just typed. Without encryption it starts locked.
- The compositor does the locking (`ext-session-lock-v1`). A small program, `universal-os-lock`, asks for it and draws the clock and the field on every display. Meanwhile the compositor shows no other window and gives keys to none. It goes on hiding everything when the program dies, and the bridge starts it again (`lock.rs`).
- The program knows nothing about right and wrong. It sends the password to the keeper. The typed password is in memory that is never written to a disk, and it is wiped. The keeper alone removes `/run/universal-os/locked`, and as long as that file is there, the screen stays locked, also after a restart of the desktop.
- It does without a library for windows or text, so it starts quickly and needs little memory. The wallpaper is a small blurred copy that the page wrote before.
- While the screen is locked, only the keys for sound, brightness and power work. The bridge lets questions about files and apps wait. Before the computer sleeps, it waits a moment until the lock is on the displays.

### Recording the screen

An app cannot see the screen by itself. It asks the portal, which asks `xdg-desktop-portal-wlr`, and that starts `bridge --share-screen`. The bridge lets the page show the question and prints the display that the user chose. Without a yes within a minute, or while the screen is locked, it prints nothing, and nothing is recorded (`system/src/sharing.rs`). Each recording needs a new yes.

The portal answers only programs that have no more rights than itself. Therefore `libexec/universal-os/session` starts the desktop without the right to wake the computer, which Debian would give it.

### Above all windows

Messages, the tools for pictures and the small picture afterwards have to be above the windows of real apps, where the page cannot draw. They are cards. The page draws the words and icons of a card on a canvas (`shell/paper.js`), so Arabic, emoji and icons look like everywhere else, and gives it to the bridge with the places that can be clicked (`shell/cards.js`). A small program, `universal-os-overlay`, puts the card on a surface above all windows (`wlr-layer-shell`) and adds the glass, the shadow, the motion, and swiping away.

- The overlay takes the keyboard only while the user picks a part of the screen, never for a message.
- It draws with the processor, without a library for windows, and only while something moves. The glass is made from one copy of the screen behind the card, so it stands still.
- The bridge starts it for the first card. It ends after eight seconds without one, so it needs no memory most of the time (`system/src/overlay.rs`).
- Only the bridge starts it and speaks with it. A click comes back as the number of the card and the name of the place. Which file a card stands for says the bridge, not the page.
- In a browser the page shows the same drawings itself.

### Messages

The bridge is the program that apps tell their messages to (`org.freedesktop.Notifications`, in `system/src/notices.rs` and `bus.rs`). It reads and shortens them, takes the marks for bold and links away, and makes pictures small. The page keeps the messages, decides by the settings what happens with each (`shell/notice-rules.js`), and shows them like its own. So the banners of real apps and of the shell are the same, and all of them stay in Notification Center. An answer of the user goes back to the app that asked.

On a locked screen nothing of a message is shown. If the user wants it, the lock says how many came.

### Pictures and recordings

`shell/capture.js` has the tools, and `system/src/capture.rs` does the work.

- **Pictures**: `grim` copies the screen, and the overlay cuts out the part, rounds the corners of a window and writes the PNG file. While the user picks a part, the screen goes on living below. A window is taken alone: the overlay puts a plain sheet behind it, so its shadow is right on every ground.
- **Which window is under the pointer** no protocol says. The overlay presses a button that no mouse has, and `rc.xml` lets this button choose the window, so the compositor finds it.
- **Recordings**: `wf-recorder` writes MP4 with H.264 and AAC, which plays everywhere. A graphics chip does the work if it can. Without one, x264 uses its fastest setting and fewer pictures a second on small processors. Frames where nothing changes are not recorded.
- The microphone and the sound of the computer come together with a link of PipeWire that ends with the recording.
- The menu bar shows a red button with the time for as long as it records. A recording ends as soon as the screen is locked, and none starts on a locked screen.
- The app Screenshot draws on a picture. Its steps can be taken back until it is saved. What the tool for hiding covers is gone from the saved file.

### Where things are kept

Each kind of thing has a folder of its own, as `system/src/save_places.rs` and `shell/data/places.js` list them: screenshots in Pictures › Screenshots, recordings of the screen in Videos › Screen Recordings, what the camera, the microphone and the scanner make, and what a phone sends. A folder is made when the first file comes.

- Settings › Saved Files changes each of them. The choice is a preference of the page, which tells it to the bridge at the start. The bridge writes it to `~/.config/universal-os/places.json` too, because a phone can send something before the page is there. It takes only folders inside the home folder, and a chosen one that is gone does not count.
- `~/.config/user-dirs.dirs` tells real apps where Pictures, Downloads and the others are. The bridge writes it once and then reads it, so a change there counts for both.
- Older versions put screenshots on the desktop. They are counted by their exact names, and moved only when the user says so.
- Downloads can be sorted by kind (`downloads.rs`). It is off at first. While it is on, the kernel tells about new files, and one that is empty or still growing waits.

### Camera and microphone

Camera and Voice Recorder are part of the page (`apps/camera.js`, `apps/voice.js`), so nothing starts for them before they are opened. Brave shows the camera and records.

- The page may use the camera and the microphone only while one of the two apps needs them: `takes.allow` asks the bridge, which gives Brave the permission through its pipe, and `takes.close` takes it back. Behind the lock nothing new can be recorded.
- A recording goes to the bridge each second (`takes.rs`) and is written to `~/.local/share/universal-os/takes`. At the end ffmpeg packs it as MP4 or M4A in the folder for its kind. The picture stays as Brave made it, only the sound becomes AAC. What a power cut leaves there is finished when the app opens the next time.
- The camera is off while its window is hidden, minimized or behind the lock. A voice recording goes on, and the menu bar shows it.

### Clock

Alarms, timers, the stopwatch and the cities are preferences, so an update and a reset keep them. `data/alarms.js` works out when something rings, and `shell/alarm-service.js` waits for it, also while the app is closed. Without an alarm or a timer nothing runs.

- `clock.next` tells the bridge the next moment (`waking.rs`). Only when the computer goes to sleep does the bridge ask the keeper to set the alarm of the clock on the board (`/sys/class/rtc/rtc0/wakealarm`), some seconds before. The keeper takes a number of seconds and nothing else. Turning off takes the time back, so an alarm never starts a computer. A system that is not installed has no keeper, and Clock says that an alarm does not wake it.
- While something rings, `clock.ring` turns the displays on and keeps the computer awake, also with a closed lid, for ten minutes at most. The sound comes from the page. A volume below 30% is raised and put back afterwards.
- The locked screen says that an alarm is ringing, but not its name. Escape or a key for the volume silences it: an alarm comes back after nine minutes, a timer does not. Nobody has to be there for ever: an alarm rings three times and is then told in a message.

### Contacts

All people are one file of vCards, `~/.local/share/universal-os/contacts.vcf`, and the version before it stays beside it as `contacts.vcf.before`. The bridge writes the file whole and keeps it private (`contacts.rs`). `data/vcard.js` reads the versions 2.1, 3.0 and 4.0 and writes 3.0. Lines that Contacts does not show are kept, so a card from another address book leaves as it came. `data/contacts.js` reads the file when somebody needs a name first: Contacts, a new letter in Mail, or the calls in Phone. Calendar reads the birthdays from there while it is open (`data/birthdays.js`) and keeps no copy.

### Calculator

`core/formula.js` reads a whole formula with its own small parser, `core/programmer.js` counts with whole numbers of 8 to 64 bits, and `data/units.js` knows the units. None of them uses `eval`. Money is changed with a free public list of rates that is asked at most every six hours, and only while the money page is open. The rates stay in the settings, so the page also works without the internet and says from which day they are.

### Reminders

`data/reminders.js` holds the rules: what repeats when, what is late, and which day and time a sentence such as "Call Mom tomorrow at 5" means. A reminder keeps its day as `YYYY-MM-DD` and its time as minutes after midnight, so it stays right when the time zone changes. `shell/reminder-service.js` tells about them, also when the app is closed. It has one timer, and only while something is still to be told. Each reminder remembers the moment it was told for, so a restart does not tell it twice.

### Notes

A note stays one text, with few signs much like Markdown, so nothing is locked in a format of its own. `core/note-text.js` turns the text into the page that is written on and back. Notes from before have no `format`: their signs are shown exactly as they were typed, and only the next change writes them in the new way. `apps/note-editor.js` keeps the page itself outside of what the window redraws, so the caret and Undo stay. Folders are a list in the settings, and deleted notes stay for 30 days.

Pictures lie in `~/.local/share/universal-os/notes`, each named after a number made from its bytes (`notes.rs`). They are made at most 1600 pixels large first. The last note that shows a picture takes it along when it is deleted for good.

### Sticky notes

They lie in a layer of the desktop, below all windows (`shell/stickies.js`), and are a list in the settings. A note keeps its own place, and on a smaller screen it is only shown where it can still be taken. The window of the app lists all of them.

### Dictionary and Weather

Both ask services on the internet that need no account, through `web.fetch`, and name them in the window. The meanings of words come from Wiktionary, the translations from the machine of MyMemory, and the weather from MET Norway. A text is only sent when the user presses Translate, in pieces of at most 450 bytes. Everything that comes back is treated as text and never as a page.

### Fonts

`fonts.rs` lists the fonts by family with `fc-list` and copies a new one to `~/.local/share/fonts`, where all apps look. Only files that say of themselves that they are TrueType or OpenType are taken. A removed font goes to the Trash. The engine of the page sees a new font only after its next start, so the window gets the letters of fonts that the user added from the bridge.

### Maps

The map is made of the pictures of openstreetmap.org. A page from the disk may not ask for them itself, so `maps.rs` does: only for a zoom step, a column and a row, never for an address. They stay in `~/.cache/universal-os/maps` for two weeks to two months and never take more than 150 MB. Places come from Nominatim and ways from the servers of FOSSGIS. Both are asked when someone presses Enter or a button, not while typing. `geo:` links and the addresses of contacts open here.

### Tips

`data/tips.js` holds what people want to do, the way here, and the way on Windows and on a Mac, which the search also finds. A tip names a shortcut by its id, so it shows the keys that the user has now. `needs` names a shortcut, a page of Settings, an app or an action, and the tip only appears in a version that has it. A test checks that every button leads somewhere.

### Scanner

The window asks the bridge for `scan.list`, `scan.start` and `scan.stop`, and gets `scan` events while a page comes in. `data/scanning.js` turns the numbers of a scanner into words and leaves out what it cannot do. A scan goes to the folder for scans. A bridge that knows nothing of scanners is named as such in the window.

### Photos

Photos shows what is in the Pictures folder. Albums and favorites are lists of paths in the settings, so no picture is copied for them. `core/picture-edit.js` keeps an edit as numbers (light, filter, cut, turn, marks) and `apps/photo-editor.js` draws them on a canvas, so every step can be undone until the picture is saved. `system/src/pictures.rs` writes the file: it keeps the time, the place and the camera that a photo tells about, and before the first change it puts the first version into `~/.local/share/universal-os/originals`, from where "Revert" takes it back. Pictures can be written as JPEG, PNG and WebP, and as a PDF that `core/picture-pdf.js` puts together. A picture of any other kind is saved beside the old one as PNG.

A disk with a folder called `DCIM` shows up in the sidebar as a camera. Importing copies by day into Pictures and Videos, leaves out what is here already, and deletes nothing on the card.

### Displays, pointer and time without use

The bridge speaks a few Wayland protocols of wlroots by itself (`system/src/wayland.rs`), so no other tool has to run for them.

- **Displays** (`displays.rs`, the rules in `displays_plan.rs`): the choice is kept for each set of connected displays in `~/.config/universal-os/displays.json`, and applied before the browser starts. The bridge counts the 15 seconds of a new picture, so it also goes back when nobody can see the question.
- **Brighter, warmer and clearer** (`tone.rs`): one table for red, green and blue that the graphics card applies to everything, through the protocol of Night Light. Brightness above 100%, Night Light, contrast, middle tones, color warmth and the calibration of a color profile all go into this one table, so it costs nothing while it is used. Above 100% the lamp is at its brightest and the table lifts dark and middle tones. Black and white stay where they are, so nothing is cut off. `shell/picture.js` sends the numbers.
- Graphics that take no table, as in many virtual computers, are asked once at the start. Settings says so then, and the slider darkens only the desktop.
- **The lamp of monitors** (`ddc.rs`): DDC/CI over the cable, written and read by the bridge. A udev rule gives the person at the computer the wires of the graphics cards, and no others.
- **Text** (`font_look.rs`): four looks are written as a file for fontconfig. Programs read it when they start.
- labwc 0.8 has no way to change how vivid colors are, and none to use the reserve of HDR displays. When it does, `tone.rs` is the place for it.
- The desktop is one window, so the menu bar and the dock are on the main display only. Apps can use the others. The lock is on all of them.
- **Mouse and touchpad** (`pointer.rs`): the bridge writes numbers and fixed words into its copy of `rc.xml`, and labwc reads it again.
- **Time without use** (`idle.rs`): labwc keeps the time and tells the bridge once. Nothing looks again and again. On battery the display turns off in half the time.
- **Power button and lid** (`buttons.rs`): systemd does its usual work. Only for another choice the bridge holds that button back.

### Keyboard and buttons of the mouse

The page keeps the choices and sends all of them at once (`keyboard.set`). The shortcuts are data in `shell/src/data/shortcuts.js`, and a test compares them with the `rc.xml` of the image, which counts until the page has said something else.

- `keyboard.rs` checks every key and name against its own tables (`keys.rs`). Only then it writes `<keybind>` and `<mousebind>` into its copy of `rc.xml`. No text of the page gets into that file. Which app, file or website a shortcut opens stays in the page. The compositor only calls `bridge --key own-1`.
- The choice is also in `~/.config/universal-os/input.json`. The session runs `bridge --prepare` before labwc starts, so the keys are there from the first moment.
- **Changed keys** (`xkb.rs`): a process of its own (`bridge --keymap`) compiles the keymap of the chosen layouts with `libxkbcommon`, so a mistake in there cannot stop the desktop. The bridge changes the symbols of single keys, lets it be compiled once more as a check, and puts it into `~/.config/xkb` as rules with a name of their own. labwc, Xwayland and the lock screen get it from there. A key with an action sends one of the signs F25 to F35, which no keyboard has.
- New keys are on trial for 15 seconds. The bridge counts, so they also go back when nobody can type or see the question.
- The bridge has a virtual keyboard (`virtual_keyboard.rs`). It presses the keys for a button of the mouse, and hears which layout is on. That is what the menu bar shows.
- One layout must have English letters, for passwords and shortcuts. If none has, the bridge adds English.

### Updates

An installed system looks for updates of Debian ten minutes after the start and then four times a day. Before it installs any, it keeps a snapshot of the system. The files of the user are not part of it. The three newest snapshots are in the start menu and in System Settings, where one can become the normal system again. Each keeps its own kernel and start image, because an update can replace them. After going back, updates pause for a week, or until somebody presses Update Now.

- A system that does not start any more goes back only when a person chooses that in the start menu.
- Everything we make ourselves is the package `universal-os`, and the image is built from it. It comes from our own signed server, which may bring only packages of that name. The keeper asks both servers in one update with one snapshot, and goes on with one if the other fails.
- Our defaults lie in `/usr`. A file of the same name in `/etc` wins and is never touched. Nothing is restarted, so new helpers must understand the page of the version before. See [releasing](releasing.md).

Apps are updated apart from this, by the bridge and as the user (`app_updates.rs`). Once a day it asks Flathub for new versions with the lowest priority for the processor and the disk. It waits for a connection that does not cost money, enough battery and 1.5 GB of free space, and after a failure for three hours. A live system keeps its files in the memory, so nothing is updated there. Like the button in the Store, an update accepts new permissions that an app asks for.

### Drivers

The kernel of Debian holds almost all drivers. What is missing in practice is firmware, a newer kernel, or one of a few drivers that are not free. System Settings › Drivers shows every part and what it needs.

- **Looking** (`hardware.rs`, `drivers.rs`): the bridge reads the parts, their names and their drivers from `/sys`, without another program. Only root may read which firmware the kernel did not find, so `universal-os-hardware.service` writes that down after each start.
- **Knowing** (`driver_tables.rs`, `system/data/`): `scripts/driver-tables.mjs` makes two small tables from Debian's own lists. They say which package holds a firmware file, and which package or newer kernel knows a device. Run it again for a new version of Debian. `test-computers.json` holds the parts of 13 computers and what has to be said about them. They were written down from public lists, not recorded.
- **Doing** (`repair.rs` in the keeper): the bridge may only send words such as `nvidia` or `firmware:firmware-realtek`. The keeper looks at the computer itself and does nothing that no part needs. It turns each word into a fixed list of packages. Other places of Debian (`contrib`, `non-free`, backports) are added only when a word needs them, and pinned so that nothing else comes from there.
- **By itself**: together with the updates, so also soon after installing, it brings free firmware and a newer kernel when a part needs them. Drivers that are not free wait for a yes. The desktop says once that there is one.
- **The first start** with a new kernel or graphics driver is a trial. A snapshot is kept before. The start menu counts one try. If the desktop does not ask the keeper within a few minutes, the computer starts the version from before, makes it the normal one again and remembers what did not work. That also works when the kernel does not start at all, after turning the computer off and on.
- **Secure Boot**: drivers that are built on the computer are signed with a key that is made there. Only a person at the keyboard can add it, so Settings shows the steps and a code for it.
- **Firmware of the computer** comes through `fwupd`, which is installed when somebody looks for it. Each device needs its own yes.

`image/test-drivers.sh` installs all of this into a small Debian system with written-down computers. It needs root, btrfs and about 10 GB, and downloads about 1.5 GB.

### The Store

The page of the Store has no network. Lists and pages come through `web.fetch` and are read by `stores/`, and everything about this computer comes from the bridge:

- `store.rs` asks Flatpak what an app and its missing parts need, how much room there is, what each app takes and which have a new version. It also keeps the newest [catalogue of the uos Store](uos-store.md) and the [results of the tests](app-tests.md), and installs files of releases.
- `windows_store.rs` runs a small Python program (`windows-catalogue`), which reads the lists of winget and of the Microsoft Store and loads an installer. It is run only with the checksum of the list.
- `apps.rs` watches the folder where Flatpak puts the entries of apps, so an app that is installed or removed in a terminal shows up without a restart.
- Flatpak keeps 500 MB of a disk free, and 200 MB when the system runs from memory. Translations come only for the languages of the user.

### Windows of real apps

Real apps have their own windows, which labwc draws above the page. `shell/real-windows.js` puts them into the dock, the app switcher and the menu bar. The page cannot draw over them, so it comes to the front when a menu, a search or Control Center opens, and shows a picture of the screen behind it. When the menu closes, the apps come back in the same order.

A real app does not share its menus. The rows in the menu bar press the keys that the app knows for them, from a fixed list in `system/src/windows.rs`.

While a window of the shell itself is chosen, all real apps are behind the shell. The native shell removes this limit.

### Windows programs

`system/src/wine.rs` runs Wine from Flathub with `flatpak run --sandbox`, which takes every right away, and then gives back the network, the screen, the sound and one folder. That folder is the space of the program: `~/.local/share/universal-os/windows/<name>/wine`. The list of its programs and their icons lie next to it, where the program cannot change them.

### Mail

`system/src/mail/` is a second process of the bridge, started as `universal-os-bridge --mail` while there is an account. The two talk in lines of JSON. It keeps one connection per account to wait for new letters (IMAP IDLE, or a look every five minutes) and one for questions. The bridge starts it again when it ends, finds the servers for a new address, and carries files between the folder of Mail and those of the user.

- TLS is done by `rustls`, letters are read by `mail-parser` and written by `mail-builder`. The small parts of IMAP and SMTP that Mail needs are our own, with tests against a small mail server inside the tests.
- Letters are not stored on the computer. The list asks for 40 at a time, with the beginning of each text, and large files are fetched only when they are saved.
- To find the servers, only the part of the address after the @ goes to `autoconfig.thunderbird.net` and to the provider itself.
- In the shell, `data/mail-ask.js` asks the bridge, or without it `data/mail-samples.js`. `apps/mail.js` does not know the difference.

How a hostile letter is kept away from the computer, and where the passwords are, is in [SECURITY.md](../SECURITY.md#mail).

### Android apps

Waydroid has a service that runs as root and a part that runs as the user. The bridge (`system/src/android.rs`) runs the second one, opens apps, and stops everything when no window of Android is left. `universal-os-android` does the rest: the download, the settings, starting, waking and stopping Android, `pm install` inside it, copies of the icons, and removing it. Its nine requests carry no names, paths or commands. An app that waits to be installed lies at one fixed place.

- Only root may talk to the service of Waydroid. The helper alone decides what the container gets: the data of Android, which only root may enter (`/home/.universal-os-android`), and the screen and the sound of the user.
- Both parts of Waydroid start through `libexec/universal-os/waydroid`, which changes a few places of the package while it runs. If a new version does not fit, it does not start.
- The service of Waydroid can start only after the helper has prepared a start. The services of LXC never start.
- Windows of Android have the name `waydroid.` and the package. Labels and icons come from apps, so they are cleaned, and links in the data of Android are never followed.
- Android gets its own network. The firewall lets it out, lets nothing in, and lets it ask this computer only for an address and for names.
- Where the desktop is drawn by the processor, Android is too. The helper writes that into the settings before each start.

### The app

`desktop/` shows the built page in a full screen window without a browser around it, so every shortcut reaches the shell. It uses [Electron](https://www.electronjs.org) and exists only to try the prototype on a normal computer. It is not part of the operating system: the native shell replaces it. The page can ask the app to close, to paste, and to search the catalogs of the stores.

### Pictures of apps

`data/app-pictures.js` knows where the picture of an app is. Linux, Windows and Android apps bring theirs along, and a web app has the one of its site. `scripts/web-icons.mjs` looks for those of every site in `stores/web-apps.js` and writes `stores/web-icons.js`; with `--check` it tells which addresses are gone. A site often has only a small sign, and then the picture of the same app by the same maker in the App Store is used. No picture is part of this project.

When a web app is installed, the bridge (`system/src/icons.rs`) fetches its picture, looks at what is in the file and not at its name, and keeps it in `~/.local/share/universal-os/icons`, so it is there without a network too. If the known address is gone, the site itself is asked. The picture leaves with the app. A page cannot read the points of a file, so the bridge also hands over pictures, but only from the folders of apps and only when they are one.

### Wallpapers

Wallpapers are computed in code and drawn once on a canvas. After that they cost the same as any picture.
