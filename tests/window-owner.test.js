import assert from 'node:assert/strict';
import { test } from 'node:test';
import { idOfWindow } from '../shell/src/data/window-owner.js';

test('windows of the browser and the Terminal belong to their apps', () => {
  assert.equal(idOfWindow({ app: 'chromium' }), 'browser');
  assert.equal(idOfWindow({ app: 'foot' }), 'terminal');
});

test('an unknown window still gets a name of its own', () => {
  const one = idOfWindow({ app: 'org.example.One' });
  assert.ok(one);
  assert.notEqual(one, idOfWindow({ app: 'org.example.Two' }));
});
