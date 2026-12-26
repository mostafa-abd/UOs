/** What Fonts shows of a font that was opened from a file. */
import { answers } from './pretend-home.js';
import assert from 'node:assert/strict';
import { test } from 'node:test';

globalThis.document ??= { addEventListener() {} };
const { fonts } = await import('../shell/src/apps/fonts.js');
const { runAction } = await import('../shell/src/core/actions.js');

test('the name of a font file is only text', async () => {
  const name = 'Amiri <b data-action=x> & more.ttf';
  answers['fonts.look'] = () => [
    { family: 'Amiri', mono: false, styles: [{ name: '<i>Bold</i>' }] },
  ];
  fonts.init();
  // There are no windows in this test, so only what is drawn into one is looked at.
  await Promise.resolve(runAction('fonts:open', `Downloads/${name}`)).catch(() => {});
  const { title, body } = fonts.render();
  assert.equal(title, 'Amiri &#60;b data-action=x&#62; &#38; more.ttf');
  assert.ok(!body.includes('<i>'));
});
