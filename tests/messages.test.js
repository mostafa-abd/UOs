import assert from 'node:assert/strict';
import { test } from 'node:test';
import { messengers } from '../shell/src/data/messengers.js';
import { storeId } from '../shell/src/data/store-ids.js';
import { webApps, webId } from '../stores/web-apps.js';

test('every service of Messages opens the address that the Store knows', () => {
  const pages = new Map(webApps.map(([name, , page]) => [webId(name), page]));
  for (const { id, page, name } of messengers) assert.equal(pages.get(storeId(id)), page, name);
  assert.equal(new Set(messengers.map(({ id }) => id)).size, messengers.length);
});
