/**
 * Draws the start menu of an installed system, which GRUB shows next to Windows or after Esc.
 * With Secure Boot GRUB takes no font but its own, so the names of the first page are pictures.
 *
 *   BROWSER="path to Chrome or Chromium" node scripts/start-menu.mjs
 */
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { close, run, send, wait } from './browser.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const target = join(root, 'image/config/includes.chroot/usr/share/universal-os/start-menu');

const WIDTH = 360;
const HEIGHT = 28;
/** GRUB draws the corners of the mark around a line and not in it. */
const CORNER = 14;
const GAP = 6;
/** The classes that /etc/grub.d/09_universal-os gives to the entries of the first page. */
const NAMES = { 'universal-os': 'Universal OS', windows: 'Windows', more: 'More Options' };

async function picture(name, html, width, height) {
  await run(`document.body.innerHTML = ${JSON.stringify(html)}; await document.fonts.ready;`);
  const { data } = await send('Page.captureScreenshot', {
    format: 'png',
    clip: { x: 0, y: 0, width, height, scale: 1 },
  });
  await writeFile(join(target, `${name}.png`), Buffer.from(data, 'base64'));
}

/** The place of the list and the look of its lines. */
const theme = ({
  color,
  selected,
  line,
  top,
  pictures,
}) => `# Made by scripts/start-menu.mjs. Change that file instead.
desktop-color: "#000000"
title-text: ""
terminal-box: "terminal_*.png"

+ boot_menu {
  left = 50%-${WIDTH / 2 + CORNER}
  top = 50%-${top}
  width = ${WIDTH + CORNER * 2}
  height = ${top * 2}
  item_font = "Unifont Regular 16"
  item_color = "${color}"
  selected_item_color = "${selected}"
  item_height = ${line}
  item_padding = 0
  item_spacing = ${CORNER * 2 + GAP}
  icon_width = ${pictures ? WIDTH : 0}
  icon_height = ${pictures ? line : 0}
  item_icon_space = ${pictures ? 0 : 16}
  selected_item_pixmap_style = "select_*.png"
  scrollbar = false
}
`;

/** Only GRUB knows how long is left, and it looks for a bar with this name. */
const time = `
+ progress_bar {
  id = "__timeout__"
  left = 50%-100
  top = 50%+130
  width = 200
  height = 4
  show_text = false
  bar_style = "track_*.png"
  highlight_style = "fill_*.png"
}
`;

try {
  await rm(target, { recursive: true, force: true });
  await mkdir(join(target, 'icons'), { recursive: true });
  await send('Page.enable');
  await send('Page.navigate', { url: 'about:blank' });
  await wait(500);
  const font = (await readFile(join(root, 'shell/fonts/inter.woff2'))).toString('base64');
  await send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  await run(`
    const face = new FontFace('Inter', 'url(data:font/woff2;base64,${font})', { weight: '100 900' });
    document.fonts.add(await face.load());
    document.body.style.cssText = 'margin:0;background:none';`);

  for (const [name, text] of Object.entries(NAMES)) {
    const weight = name === 'more' ? 400 : 600;
    const color = name === 'more' ? '#ffffffb0' : '#fff';
    await picture(
      `icons/${name}`,
      `<div style="width:${WIDTH}px;height:${HEIGHT}px;text-align:center;color:${color};font:${weight} 21px/${HEIGHT}px Inter;letter-spacing:-0.01em">${text}</div>`,
      WIDTH,
      HEIGHT,
    );
  }

  /** GRUB stretches the middle of nine pieces, so round corners stay round. */
  const nine = async (name, corner, color) => {
    const size = corner * 2 + 1;
    const parts = { nw: [0, 0], n: [1, 0], ne: [2, 0], w: [0, 1], c: [1, 1], e: [2, 1] };
    Object.assign(parts, { sw: [0, 2], s: [1, 2], se: [2, 2] });
    const at = [0, corner, corner + 1];
    const long = [corner, 1, corner];
    for (const [part, [column, line]] of Object.entries(parts))
      await picture(
        `${name}_${part}`,
        `<div style="position:absolute;overflow:hidden;left:0;top:0;width:${long[column]}px;height:${long[line]}px"><div style="position:absolute;left:${-at[column]}px;top:${-at[line]}px;width:${size}px;height:${size}px;border-radius:${corner}px;background:${color}"></div></div>`,
        long[column],
        long[line],
      );
  };
  await nine('select', CORNER, '#ffffff2e');
  await nine('track', 2, '#ffffff38');
  await nine('fill', 2, '#ffffff');
  await nine('terminal', 8, '#1c1c1e');

  // The words of the first page are in its pictures, so GRUB writes its own in the color of the back.
  const black = { color: '#000000', selected: '#000000' };
  const first = theme({
    ...black,
    line: HEIGHT,
    top: (HEIGHT + CORNER * 2 + GAP) * 1.5,
    pictures: true,
  });
  await writeFile(join(target, 'theme.txt'), first + time);
  const more = theme({ color: '#c8c8cc', selected: '#ffffff', line: 16, top: 200 });
  await writeFile(join(target, 'more.txt'), more);
  console.log(`The start menu is in ${target}`);
} finally {
  await close();
}
