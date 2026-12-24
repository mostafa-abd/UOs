import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

const { appleApps, details, microsoftApps, paragraphs, shelf, shelves } =
  await import('../stores/shelves.js');

const realFetch = globalThis.fetch;
let asked = [];
/** Answers like the real stores, without a network. */
function answer(answers) {
  asked = [];
  globalThis.fetch = async (url) => {
    asked.push(String(url));
    const [, body] = Object.entries(answers).find(([part]) => String(url).includes(part)) ?? [];
    if (typeof body === 'string') return new Response(body);
    return body ? Response.json(body) : new Response('', { status: 404 });
  };
}
afterEach(() => (globalThis.fetch = realFetch));

const flathubApp = {
  app_id: 'org.chat.Chat',
  name: 'Chat',
  developer_name: 'Chat Makers',
  summary: 'Talk to people',
  icon: 'https://dl.flathub.org/a.png',
  verification_verified: true,
  installs_last_month: 4200,
};

test('every store has a front and categories with names of their own', () => {
  assert.deepEqual(Object.keys(shelves), ['linux', 'microsoft', 'apple', 'android']);
  for (const { front, kinds } of Object.values(shelves)) {
    const all = { ...front, ...kinds };
    assert.equal(Object.keys(all).length, Object.keys(front).length + Object.keys(kinds).length);
    for (const [name, load] of Object.values(all)) assert.ok(name && typeof load === 'function');
  }
});

test('a list is asked once, and knows whether there is more', async () => {
  answer({ 'collection/popular': { hits: [flathubApp], totalPages: 3 } });
  const first = await shelf('linux', 'popular', { part: 2 });
  assert.equal(first.more, true);
  assert.equal(first.apps[0].id, 'linux-org.chat.Chat');
  assert.equal(first.apps[0].installs, 4200);
  await shelf('linux', 'popular', { part: 2 });
  assert.equal(asked.length, 1);
  assert.match(asked[0], /page=2/);
  await assert.rejects(shelf('linux', '../secret'), /Unknown list/);
});

test('ordinary installers come first in the lists of Microsoft', async () => {
  const product = (productId, title) => ({ productId, title, publisherName: 'M' });
  answer({
    GetComputedProductsList: {
      productsList: [product('9NKSQGP7F2NH', 'Package'), product('XPDM1ZW6815MQM', 'Installer')],
      totalCount: 2,
    },
  });
  const { apps, more } = await shelf('microsoft', 'popular');
  assert.deepEqual(
    apps.map(({ name, way }) => [name, way]),
    [
      ['Installer', 'wine'],
      ['Package', 'windowsSpace'],
    ],
  );
  assert.equal(more, false);
  assert.deepEqual(microsoftApps([{ productId: 'x" onclick', title: 'No' }]), []);
});

test('one app in a list of Apple is read like many', () => {
  const entry = {
    id: { label: 'https://apps.apple.com/app/id1', attributes: { 'im:id': '1' } },
    'im:name': { label: 'Photo <b>App</b>' },
    'im:image': [{ label: 'https://is1-ssl.mzstatic.com/a.png' }],
    'im:price': { label: '$4.99', attributes: { amount: '4.99' } },
  };
  const [app] = appleApps(entry, 'mac');
  assert.equal(app.id, 'mac-1');
  assert.equal(app.price, '$4.99');
  assert.doesNotMatch(app.name, /[<>]/);
  assert.deepEqual(appleApps(undefined, 'mac'), []);
});

test('the text of a page becomes paragraphs without markup', () => {
  assert.deepEqual(
    paragraphs('<p>First &amp; best</p><ul><li>One</li><li>Two</li></ul><p>———</p>'),
    ['First & best', '• One', '• Two'],
  );
  assert.deepEqual(paragraphs(null), []);
});

test('a page of Flathub has size, permissions and who stands behind it', async () => {
  answer({
    'appstream/org.chat.Chat': {
      ...flathubApp,
      description: '<p>Talk to\n people.</p>',
      urls: { homepage: 'https://chat.example/' },
      screenshots: [
        {
          sizes: [
            { width: '2000', src: 'https://dl.flathub.org/big.png' },
            { width: '1200', src: 'https://dl.flathub.org/right.png' },
          ],
        },
        { sizes: [{ width: '1200', src: 'https://elsewhere.example/a.png' }] },
      ],
    },
    'summary/org.chat.Chat': {
      download_size: 10,
      installed_size: 30,
      metadata: { permissions: { shared: ['network'] } },
    },
    'verification/org.chat.Chat': { verified: true },
  });
  const page = await details('linux-org.chat.Chat');
  assert.deepEqual(page.text, ['Talk to people.']);
  assert.deepEqual(page.images, ['https://dl.flathub.org/right.png']);
  assert.equal(page.disk, 30);
  assert.equal(page.verified, true);
  assert.deepEqual(page.permissions.shared, ['network']);
  // The number of installs did not come, and the page is there without it.
  assert.equal(page.installs, 0);
  assert.equal(await details('win-something'), null);
  assert.equal(await details('android-org.fdroid.fdroid'), null, 'it is not in Google Play');
});
