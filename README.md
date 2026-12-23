# Universal OS

A light, secure desktop operating system for old and new computers, with one Store for apps from Linux, Windows, Android and the web.

![The Universal OS desktop in light appearance](docs/images/desktop-light.jpg)
![Weather, Calculator and Control Center in dark appearance](docs/images/desktop-dark.jpg)

> **Status: version 0.1.0, the first version of the interface.** The desktop runs in the browser and as an app, with sample data. In the [image](image/README.md) it is connected to the computer: real apps from Flathub and the web, files, photos, music, networks and sound. The image is a test for developers. It runs from a USB stick. An installer is written, but has not been tried on a disk yet. See the [roadmap](docs/roadmap.md).

## Goals

- **Light.** The target is a computer with 2 GB of memory and no graphics card.
- **Familiar.** A clean glass desktop with a dock, a menu bar, widgets and smooth motion.
- **A store for each system.** Google Play, Microsoft Store, App Store and Linux apps are in one place, and one search asks all the catalogs that allow it.
- **Honest.** The Store says how an app will run on your computer before you install it.
- **Secure by default.** Confined apps, a private space for each Windows app, and updates that can roll back.

[Goals](docs/goals.md) has the targets, how each one is checked, and the limits.

## Try the prototype

You need [Node.js](https://nodejs.org) 20 or newer.

```sh
git clone https://github.com/mostafa-abd/UOs.git
cd UOs
npm ci
npm run dev
```

Open <http://localhost:8765>. To get one HTML file that works offline, run `npm run build` and open `dist/universal-os.html`.

### Try it as an app

The app fills the screen, without tabs or an address bar, and all shortcuts go to the shell. It needs Node.js 22.12 or newer, and about 700 MB of disk space for Electron and the finished app.

```sh
npm --prefix desktop ci
npm run app
```

`npm run app:package` puts the finished app in `dist/app`. To leave it, choose **Shut Down…** in the system menu or press `Alt` `F4`.

### Keyboard shortcuts

Shortcuts work like on a Mac. On a PC keyboard, `Alt` and the Windows key are both ⌘, the two together are ⌥⌘, and `Ctrl` is ⌃.

| Keys                       | Action                              |
| -------------------------- | ----------------------------------- |
| `⌘` `Space` or `⌃` `Space` | Search                              |
| `⌘` `Tab`                  | Switch between open apps            |
| `⌘` `T`, `⌘` `W`           | Open and close a tab                |
| `⌃` `Tab`, `⇧⌘` `\`        | Next tab, all tabs                  |
| `⌘` `H`, `⌘` `M`, `⌘` `Q`  | Hide, minimize, quit                |
| `⌃⌘` `F`                   | Full screen                         |
| `⌃` `←`, `⌃` `→`           | Move between desktops               |
| `⌃` `↑` or `F3`, `⌃` `↓`   | Mission Control, windows of one app |
| `F11`                      | Show the desktop                    |
| `⌥⌘` `Esc`                 | Force quit                          |
| `Space`, `Enter` on a file | Quick Look, rename                  |

Menus show the rest, and **System Settings › Keyboard** lists them all. Browsers and Windows keep some of these keys for themselves, so shortcuts work best in the app. There, `Alt` `Tab` and the Windows key go to the shell while it is in front. A switch in the same settings page gives them back to Windows. Windows never passes on `Alt` `Space`, so search with the Windows key and `Space`, or `Ctrl` `Space`.

Drag a window to a screen edge to tile it, or rest the pointer on its green button.

### What is simulated

In the browser and in the app, everything about the computer is a demo with sample data: installs, files, Wi-Fi, battery, weather, music and the web browser. Settings, notes and reminders are saved in your browser only.

In the image these are real. Mail and Messages are still samples there. Android apps are written but not tried yet. Windows programs open through Wine, which does not run all of them. The [list of what works](image/README.md#what-works) is kept up to date.

## Project layout

| Path              | Contents                                                                                                                                                                                                 |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `shell/src/core`  | DOM helpers, actions, preferences, and logic without a DOM                                                                                                                                               |
| `shell/src/shell` | Windows, dock, menu bar, search, Control Center and overlays                                                                                                                                             |
| `shell/src/apps`  | One file for each built-in app                                                                                                                                                                           |
| `shell/src/art`   | Icons, symbols and wallpapers, all drawn in code                                                                                                                                                         |
| `shell/src/data`  | App catalog, settings list and sample content                                                                                                                                                            |
| `shell/styles`    | Design tokens and styles                                                                                                                                                                                 |
| `desktop`         | The app that shows the shell in full screen                                                                                                                                                              |
| `system`          | The program that connects the shell with the computer, in Rust                                                                                                                                           |
| `image`           | Builds the bootable image, with its start-up screen                                                                                                                                                      |
| `migration`       | Tools that show what can move from Windows, and move programs with their data                                                                                                                            |
| `stores`          | Search in the real catalogs of other stores                                                                                                                                                              |
| `scripts`         | Development server, single-file build and the start-up screen                                                                                                                                            |
| `tests`           | Unit tests                                                                                                                                                                                               |
| `docs`            | [Goals](docs/goals.md), [architecture](docs/architecture.md), [design](docs/design.md), [roadmap](docs/roadmap.md), [running every app](docs/compatibility.md), [moving from Windows](docs/migration.md) |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Reports from old computers are especially useful. For security problems, follow [SECURITY.md](SECURITY.md).

## License

The source code is public, but this is **not an open source project**. Copyright © 2026 Mostafa Abd. All rights reserved.

You may read the code, run it to try it, open issues, and send changes for review. You may not sell it, publish your own version, or use it in another project without written permission. The full terms are in [LICENSE](LICENSE).

All icons, symbols and wallpapers here are original work made for this project. Universal OS is an independent project and is not affiliated with Apple, Microsoft, Google or any other company. Product names in the sample Store belong to their owners.
