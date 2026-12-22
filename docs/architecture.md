# Architecture

## The operating system (planned)

Nothing in this section is built yet. Memory use will be measured on real 2 GB computers before any number is published.

| Layer        | Choice                      | Why                                                  |
| ------------ | --------------------------- | ---------------------------------------------------- |
| Base         | Debian 13, minimal          | Stable, wide hardware support, long security updates |
| Compositor   | labwc (Wayland)             | Small, and works without a graphics card             |
| Shell        | Rust and GTK 4              | Memory safety and low overhead                       |
| Windows apps | Wine and Proton             | Runs apps without a virtual machine                  |
| Android apps | Waydroid                    | Runs Android in a container on the same kernel       |
| Security     | AppArmor and per-app spaces | Limits what each app can reach                       |
| Memory       | zram                        | Compressed swap for computers with little memory     |
| Updates      | Snapshots with rollback     | A failed update does not break the computer          |

### Limits we accept

- No compatibility layer runs every app. The Store shows a rating for each one.
- iOS apps are not supported, and macOS apps are out of scope for now.
- Some games refuse to run because of their anti-cheat software.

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

### Wallpapers

Wallpapers are computed in code and drawn once on a canvas. After that they cost the same as any picture.
