import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

const { installer, otherVersions, sameApp, search } = await import('../stores/index.js');

const realFetch = globalThis.fetch;
const asked = [];
/** Answers like the real stores, without a network. */
function answer(answers) {
  asked.length = 0;
  globalThis.fetch = async (url, options) => {
    asked.push({ url: String(url), body: options?.body });
    const [, body] = Object.entries(answers).find(([part]) => String(url).includes(part)) ?? [];
    return body ? Response.json(body) : new Response('', { status: 404 });
  };
}
afterEach(() => (globalThis.fetch = realFetch));

const phoneApp = {
  trackId: 1,
  trackName: 'Chat Messenger: Fast & Safe',
  artistName: 'Chat FZ-LLC',
  primaryGenreName: 'Social',
  artworkUrl100: 'https://is1-ssl.mzstatic.com/a.jpg',
  trackViewUrl: 'https://apps.apple.com/app/id1',
};
const linuxApp = (more) => ({
  app_id: 'org.chat.Chat',
  name: 'Chat',
  developer_name: 'Chat FZ-LLC',
  summary: 'Talk',
  icon: 'https://dl.flathub.org/a.png',
  verification_verified: true,
  ...more,
});
const microsoftApp = (id, more) => ({
  PackageIdentifier: id,
  PackageName: 'Chat',
  Publisher: 'Chat FZ-LLC',
  ...more,
});

test('text and addresses from a store cannot carry markup or lead elsewhere', async () => {
  answer({
    'entity=software': {
      results: [
        {
          ...phoneApp,
          trackName: '<img src=x onerror="alert(1)">Chat\u0000\u202E',
          artworkUrl100: 'https://evil.example/a.jpg',
          trackViewUrl: 'javascript:alert(1)',
        },
      ],
    },
    'entity=macSoftware': { results: [] },
  });
  const [app] = await search('apple', 'chat');
  assert.equal(app.name, 'img src=x onerror=alert(1)Chat');
  assert.equal(app.image, null);
  assert.equal(app.page, null);
});

test('a search sends only the words and a country', async () => {
  answer({ 'itunes.apple.com': { results: [] } });
  await search('apple', '  chat & talk ', { country: 'EG' });
  for (const { url } of asked) {
    const { searchParams } = new URL(url);
    assert.deepEqual([...searchParams.keys()], ['term', 'entity', 'country', 'limit']);
    assert.equal(searchParams.get('term'), 'chat & talk');
    assert.equal(searchParams.get('country'), 'eg');
  }
  asked.length = 0;
  assert.deepEqual(await search('apple', ' a '), []);
  assert.equal(asked.length, 0);
  await assert.rejects(search('constructor', 'chat'), /Unknown store/);
});

test('ordinary installers run through Wine and Store packages need Windows', async () => {
  answer({
    manifestSearch: { Data: [microsoftApp('XPDM1ZW6815MQM'), microsoftApp('9NBLGGH4VVNH')] },
  });
  const ways = (await search('microsoft', 'chat')).map(({ way }) => way);
  assert.deepEqual(ways, ['wine', 'windowsSpace']);
});

test('an installer needs a safe address and a checksum', async () => {
  const file = (InstallerUrl, InstallerSha256) => ({
    Architecture: 'x64',
    InstallerType: 'exe',
    InstallerUrl,
    InstallerSha256,
  });
  const good = file('https://chat.example/setup.exe', 'A'.repeat(64));
  const manifest = (...Installers) => ({
    packageManifests: { Data: { Versions: [{ Installers }] } },
  });
  answer(
    manifest(
      file('http://chat.example/a.exe', 'a'.repeat(64)),
      file('https://x.example/b', ''),
      good,
    ),
  );
  const found = await installer('microsoft-XPDM1ZW6815MQM');
  assert.equal(found.url, good.InstallerUrl);
  assert.equal(found.sha256, 'a'.repeat(64));
  answer(manifest());
  assert.equal(await installer('XPDM1ZW6815MQM'), null);
  assert.equal(await installer('9NBLGGH4VVNH'), null);
});

test('the same app needs the same name and the same maker', () => {
  const app = (name, maker) => ({ name, maker });
  const same = [
    ['VLC media player', 'VideoLAN', 'VLC', 'VideoLAN et al.'],
    ['Telegram Messenger', 'Telegram FZ-LLC', 'Telegram', 'Telegram FZ-LLC'],
    ['Spotify: Music and Podcasts', 'Spotify', 'Spotify', 'Spotify AB'],
  ];
  for (const [a, b, c, d] of same) assert.ok(sameApp(app(a, b), app(c, d)), a);
  const different = [
    ['WhatsApp', 'WhatsApp Inc.', 'WhatsApp', 'Someone Else Inc.'],
    ['Photoshop Express', 'Adobe Inc.', 'Adobe Photoshop', 'Adobe Inc.'],
    ['Chat', 'Software Company Ltd', 'Chat', 'Other Software Company Ltd'],
  ];
  for (const [a, b, c, d] of different) assert.ok(!sameApp(app(a, b), app(c, d)), a);
});

test('an iPhone app finds its versions here, the lightest first', async () => {
  answer({
    'entity=software': { results: [phoneApp] },
    'entity=macSoftware': { results: [] },
    flathub: { hits: [linuxApp({ developer_name: 'A Copycat' }), linuxApp()] },
    manifestSearch: { Data: [microsoftApp('XPDM1ZW6815MQM')] },
  });
  const [app] = await search('apple', 'chat');
  assert.deepEqual(
    (await otherVersions(app)).map(({ way }) => way),
    ['direct', 'wine'],
  );
  // One store that does not answer does not hide the other.
  answer({ manifestSearch: { Data: [microsoftApp('XPDM1ZW6815MQM')] } });
  assert.deepEqual(
    (await otherVersions(app)).map(({ way }) => way),
    ['wine'],
  );
});
