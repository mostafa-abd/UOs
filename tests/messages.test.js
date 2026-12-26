import assert from 'node:assert/strict';
import { test } from 'node:test';
import { prefs } from '../shell/src/core/prefs.js';
import { awakeServices, fromService, newIn } from '../shell/src/data/chats.js';
import { messengers } from '../shell/src/data/messengers.js';
import { storeId } from '../shell/src/data/store-ids.js';
import { webApps, webId } from '../stores/web-apps.js';

test('every service of Messages opens the address that the Store knows', () => {
  const pages = new Map(webApps.map(([name, , page]) => [webId(name), page]));
  for (const { id, page, name } of messengers) assert.equal(pages.get(storeId(id)), page, name);
  assert.equal(new Set(messengers.map(({ id }) => id)).size, messengers.length);
});

test('the title of a page says how much is new', () => {
  assert.equal(newIn('(3) WhatsApp'), 3);
  assert.equal(newIn('\u200e(12) WhatsApp'), 12);
  assert.equal(newIn('(99+) Discord | #general'), 99);
  assert.equal(newIn('• Discord | Friends'), true);
  assert.equal(newIn('* general - My Team - Slack'), true);
  for (const title of [
    'WhatsApp',
    'Chat (3 people)',
    '3 ways to cook',
    '(new) Page',
    '',
    undefined,
  ])
    assert.equal(Number(newIn(title)), 0, String(title));
});

test('a notification of the browser belongs to the service whose page sent it', () => {
  prefs.installed = ['wa', 'web-messenger'];
  assert.deepEqual(fromService('web.whatsapp.com\n\nSee you at ten\nBye'), {
    app: 'wa',
    text: 'See you at ten\nBye',
  });
  assert.equal(fromService('www.messenger.com\nHi').app, 'web-messenger');
  assert.equal(fromService('web.whatsapp.com').text, '');
  // Other pages, services that are not here, and people who write an address.
  assert.equal(fromService('example.com\n\nHello'), null);
  assert.equal(fromService('web.telegram.org\n\nHello'), null);
  assert.equal(fromService('web.whatsapp.com.example.com\nHello'), null);
  assert.equal(fromService('Look at web.whatsapp.com\nHello'), null);
  assert.equal(fromService(undefined), null);
});

test('only services that are still here stay awake', () => {
  prefs.installed = ['wa', 'code'];
  prefs.messagesAwake = ['wa', 'web-telegram', 'code'];
  assert.deepEqual(awakeServices(), ['wa']);
});
