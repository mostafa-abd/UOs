# Contributing

Thank you for helping. The project is young, so small and focused changes are the easiest to accept.

## License of your contributions

The project is source-available, not open source. By opening a pull request you accept [section 4 of the license](LICENSE): you keep the copyright in your work, and you let the owner use, change, sell and relicense it. Only send work that is yours to give.

The owner reviews every change and decides what is merged.

## Set up

```sh
npm ci
npm run dev
```

## Before you open a pull request

```sh
npm run format
npm run lint
npm test
npm run build
```

Then check your change in the browser, in light and dark appearance, with **Reduce glass** on, and at phone width.

## Rules

- **Stay light.** The shell has no runtime dependencies. Open an issue before you add one.
- **Animate only `transform`, `opacity` and `clip-path`** where you can. Respect **Reduce motion**.
- **Put logic without a DOM in `shell/src/core`** or in a pure module, and test it.
- **Use the design tokens** in `shell/styles/tokens.css` instead of new colors.
- **Use only original or openly licensed artwork.** Do not add fonts, icons, logos or wallpapers copied from another operating system.
- **Escape anything a person typed** with `esc()` before it goes into markup.

## Add a built-in app

1. Add its name, colors and window size to `shell/src/data/system-apps.js`.
2. Draw its icon in `shell/src/art/app-art.js`, with the parts of `light.js`, and give it a tile in the same file.
3. Create `shell/src/apps/<name>.js` that exports `render()` and, if needed, `init()`.
4. Register it in `shell/src/apps/index.js`.

## Commits

Use the [Conventional Commits](https://www.conventionalcommits.org) style, for example `feat(dock): add recent apps`. One commit does one thing.
