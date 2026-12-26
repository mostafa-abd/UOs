import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

// windows.js needs a page, so this looks at its text: a menu can be open longer than its window.
test('actions for a window leave one alone that was closed', async () => {
  const code = await readFile(new URL('../shell/src/shell/windows.js', import.meta.url), 'utf8');
  for (const name of ['tileWindow', 'sizeWindow', 'centerWindow', 'toggleFull']) {
    const body = code.split(`function ${name}(`)[1].split('\n}\n')[0];
    assert.match(body, /const win = windows\.get\(id\);\s*(\/\/[^\n]*\s*)?if \(!win\b/, name);
  }
});
