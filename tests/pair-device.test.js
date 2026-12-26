import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pairingDialog } from '../shell/src/apps/pair-device.js';

test('each kind of question of a Bluetooth device has its dialog', () => {
  const typed = pairingDialog({ type: '004711', typed: 2 }, 'Keys <1>');
  assert.equal(typed.match(/class="typed"/g).length, 2);
  assert.ok(typed.includes('aria-label="0 0 4 7 1 1"') && !typed.includes('<1>'));
  assert.ok(!typed.includes('class="primary"'), 'the keyboard itself ends it');
  assert.ok(pairingDialog({ same: '000007' }, 'x').includes('same code'));
  assert.ok(pairingDialog({ allow: true }, 'x').includes('your device'));
  assert.ok(pairingDialog({ ask: 'number' }, 'x').includes('inputmode="numeric"'));
  assert.ok(!pairingDialog({ ask: 'code' }, 'x').includes('inputmode'));
});
