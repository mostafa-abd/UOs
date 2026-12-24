import assert from 'node:assert/strict';
import { test } from 'node:test';

globalThis.localStorage = { getItem: () => null, setItem() {} };
const icons = await import('../shell/src/art/icons.js');
const { measure } = await import('../shell/src/art/bake.js');
const { appArt, tiles } = await import('../shell/src/art/app-art.js');
const { glyphs } = await import('../shell/src/art/glyphs.js');
const { iconFor } = await import('../shell/src/data/apps.js');
const { colorOf } = await import('../shell/src/data/app-pictures.js');
const { catalog, storeOf } = await import('../shell/src/data/catalog.js');
const { prefs } = await import('../shell/src/core/prefs.js');
const { systemApps } = await import('../shell/src/data/system-apps.js');

const source = (html) => {
  const [, address] = /^<img class="icon" src="data:image\/svg\+xml,([^"]+)" alt=""/.exec(html);
  return decodeURIComponent(address);
};

/** Every drawing is a document of its own, so whatever it points to has to be in it, once. */
function check(svg, name) {
  const ids = [...svg.matchAll(/\sid='([^']+)'/g)].map(([, id]) => id);
  assert.equal(new Set(ids).size, ids.length, `${name} uses a name twice`);
  for (const [, id] of svg.matchAll(/(?:url\(|href=')#([^)']+)/g))
    assert.ok(ids.includes(id), `${name} points to ${id}, which is not there`);
  assert.doesNotMatch(svg, /undefined|NaN|@|\[object/, name);
}

test('every icon is complete in every style', () => {
  for (const style of ['default', 'dark', 'clear', 'tinted']) {
    prefs.iconStyle = style;
    for (const key of Object.keys(glyphs)) check(source(icons.appIcon(key)), `${key} ${style}`);
    for (const id of Object.keys(systemApps)) check(source(iconFor(id)), `${id} ${style}`);
    check(source(icons.letterIcon('Zebra', '#2f7de1')), `letter ${style}`);
  }
  prefs.iconStyle = 'default';
});

test('folders, files, disks and the trash are complete', () => {
  for (const color of Object.keys(icons.folderColors))
    check(source(icons.folderIcon(color)), color);
  for (const label of ['PDF', '', '7Z', 'CONFIG'])
    check(source(icons.fileIcon(label, '#0a7aff')), label);
  for (const kind of ['inside', 'outside', 'disc']) check(source(icons.diskIcon(kind)), kind);
  assert.notEqual(icons.trashIcon(true), icons.trashIcon(false));
});

test('the same icon has the same markup, so nothing is drawn again for no reason', () => {
  for (const id of ['files', 'calendar', 'vlc']) assert.equal(iconFor(id), iconFor(id));
});

test('stores and new apps have a drawing and a tile', () => {
  const names = ['android', 'windows', 'apple', 'linux', 'web', 'uos'].map((id) => `store-${id}`);
  for (const key of [...names, 'player', 'phone', 'office', 'screenshot', 'drivers'])
    assert.ok(appArt[key] && tiles[key], key);
  for (const { name, real } of Object.values(storeOf))
    assert.notEqual(iconFor(real), icons.letterIcon(name, colorOf(name)), name);
});

test('an app without a picture shows its first letter, in any script', () => {
  const letter = (name) => icons.letterIcon(name, colorOf(name));
  assert.equal(letter('Écran'), icons.letterIcon('E', colorOf('Écran')));
  assert.match(source(letter('واتساب')), />و<\/text>/);
  assert.match(source(letter('<img onerror=x>')), /^<svg/);
  assert.equal(source(letter('…')), source(icons.letterIcon('?', colorOf('…'))));
  assert.equal(colorOf('Zebra'), colorOf('Zebra'));
});

test('a picture from outside cannot leave its place', () => {
  const icon = icons.imageIcon('https://x.org/a.png"onload="alert(1)', true, '"><b>');
  assert.doesNotMatch(icon, /onload="|<b>/);
});

test('only samples in a browser are drawn, and nobody is asked for pictures', () => {
  for (const { id } of catalog) assert.match(iconFor(id), /^<img class="icon" src="data:/, id);
});

test('the place of a picture is found, whatever room there is around it', () => {
  const side = 64;
  const draw = (inside) => {
    const points = new Uint8Array(side * side * 4);
    for (let i = 0; i < side * side; i++)
      if (inside(i % side, Math.floor(i / side))) points[i * 4 + 3] = 255;
    return measure(points, side);
  };
  assert.equal(
    draw(() => false),
    null,
  );
  assert.deepEqual(
    draw(() => true),
    { x: 0, y: 0, width: 1, height: 1, full: true },
  );
  const small = draw((x, y) => x >= 16 && x < 48 && y >= 24 && y < 40);
  assert.deepEqual(small, { x: 0.25, y: 0.375, width: 0.5, height: 0.25, full: false });
  // A round picture stands on the tile, and a square with round corners is a tile already.
  assert.equal(draw((x, y) => Math.hypot(x - 31.5, y - 31.5) < 30).full, false);
  const corner = (at) => Math.max(0, 14 - at, at - 49);
  assert.equal(draw((x, y) => Math.hypot(corner(x), corner(y)) < 14).full, true);
  // Too small to be more than a sign.
  assert.equal(draw((x, y) => x > 24 && x < 40 && y > 24 && y < 40).full, false);
});
