import assert from 'node:assert/strict';
import { test } from 'node:test';

const { catalog, findApp, modes, rate, sources, wayOf, ways } =
  await import('../shell/src/data/catalog.js');
const { glyphs } = await import('../shell/src/art/glyphs.js');
const { symbols } = await import('../shell/src/art/symbols.js');
const { settingsPanes } = await import('../shell/src/data/settings-panes.js');
const { folders } = await import('../shell/src/data/folders.js');

test('every app points to a known source, glyph and alternative', () => {
  assert.equal(new Set(catalog.map((app) => app.id)).size, catalog.length);
  for (const app of catalog) {
    assert.ok(sources[app.source], app.id);
    assert.ok(glyphs[app.glyph], app.id);
    if (app.alternative) assert.ok(findApp(app.alternative), app.id);
  }
});

test('modes, settings and folders only use things that exist', () => {
  for (const mode of Object.values(modes)) assert.ok(mode.apps.every(findApp));
  for (const pane of settingsPanes) assert.ok(glyphs[pane.glyph], pane.id);
  for (const id of Object.keys(folders)) assert.ok(symbols[id], id);
});

test('ratings depend on memory, limits and support', () => {
  const app = { memory: 4, source: 'linux' };
  assert.equal(rate(app, 2).level, 'no');
  assert.equal(rate(app, 4).level, 'ok');
  assert.equal(rate({ memory: 2, source: 'linux', limits: 'slow' }, 2).level, 'limited');
  assert.equal(rate({ memory: 2, source: 'linux', unsupported: 'never' }, 16).level, 'no');
});

test('every app has a way to run, and ways that need setup explain themselves', () => {
  for (const app of catalog) assert.ok(ways[wayOf(app)]?.about, app.id);
  for (const [id, way] of Object.entries(ways)) {
    if (!way.setup) continue;
    assert.ok(way.reason && way.setup.title && way.setup.text && way.setup.button, id);
    const sample = catalog.find((app) => wayOf(app) === id);
    assert.ok(sample && symbols[way.setup.icon], id);
    assert.ok(sample.memory >= (way.setup.memory ?? 0), id);
    assert.equal(rate(sample, 16).level, 'limited', id);
  }
});
