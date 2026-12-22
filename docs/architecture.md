# Architecture

## The operating system (planned)

Nothing in this section is built yet. The choices serve the [goals](goals.md), which also list what can be promised and what cannot.

| Layer        | Choice                      | Why                                                     |
| ------------ | --------------------------- | ------------------------------------------------------- |
| Base         | Debian 13, minimal          | Stable, wide hardware support, long security updates    |
| Compositor   | labwc (Wayland)             | Small, and works without a graphics card                |
| Shell        | Rust and GTK 4              | Memory safety and low overhead                          |
| Windows apps | Wine and Proton             | Runs apps on the same kernel, without a virtual machine |
| Android apps | Waydroid                    | Runs Android in a container on the same kernel          |
| Security     | AppArmor and per-app spaces | Limits what each app can reach                          |
| Memory       | zram                        | Compressed swap for computers with little memory        |
| Updates      | Snapshots with rollback     | A failed update does not break the computer             |

### Limits we accept

- No compatibility layer runs every app, so the Store shows a rating for each one. [Apps from other systems](goals.md#apps-from-other-systems) has the details.
- Wine and the Android container run only while one of their apps is open. The first app therefore takes longer to start.
- An app with a license that does not fit ours, such as an office suite, is shipped as a separate program and is never built into the system.

## The shell prototype

The prototype in `shell/` is plain HTML, CSS and JavaScript modules. It exists to settle the design before the native shell is written.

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

### The app

`desktop/` shows the built page in a full screen window without a browser around it, so every shortcut reaches the shell. It uses [Electron](https://www.electronjs.org) and exists only to try the prototype on a normal computer. It is not part of the operating system: the native shell replaces it. The page can ask the app for one thing, which is to close.

### Wallpapers

Wallpapers are computed in code and drawn once on a canvas. After that they cost the same as any picture.
