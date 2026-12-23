import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

const { forget, installer, makerSite, otherVersions, sameApp, search } =
  await import('../stores/index.js');
const { similarApps, webApps } = await import('../stores/web-apps.js');

const realFetch = globalThis.fetch;
const asked = [];
/** Answers like the real stores, without a network. */
function answer(answers) {
  asked.length = 0;
  forget();
  globalThis.fetch = async (url, options) => {
    asked.push({ url: String(url), body: options?.body });
    const [, body] = Object.entries(answers).find(([part]) => String(url).includes(part)) ?? [];
    if (typeof body === 'string') return new Response(body);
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
  for (const { url, body } of asked) {
    if (body) assert.doesNotMatch(body, /EG|country/i);
    if (body) continue;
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

test('the website of a maker is public and safe', async () => {
  const from = (PublisherUrl) => ({
    packageManifests: { Data: { Versions: [{ DefaultLocale: { PublisherUrl } }] } },
  });
  answer(from('https://chat.example/get'));
  assert.equal(await makerSite('microsoft-XPDM1ZW6815MQM'), 'https://chat.example/get');
  for (const url of [
    'http://chat.example/',
    'https://router.local/',
    'javascript:alert(1)',
    null,
  ]) {
    answer(from(url));
    assert.equal(await makerSite('microsoft-XPDM1ZW6815MQM'), null, url);
  }
  assert.equal(await makerSite('npp/../x'), null);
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
  assert.equal(app.best, 'direct');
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

const onPhone = (more) => ({
  id: 'iphone-1',
  store: 'apple',
  way: 'iphone',
  name: 'Chat: Fast & Safe',
  maker: 'Chat FZ-LLC',
  about: 'Social',
  bundle: 'com.chat.ios',
  site: 'www.chat.example',
  ...more,
});
const named = (...ids) => ids.map((id) => ({ target: { package_name: id } }));
const playPage = (name, maker) =>
  `<html><script type="application/ld+json" nonce="x">${JSON.stringify({ name, author: { name: maker }, image: 'https://play-lh.googleusercontent.com/a' })}</script></html>`;

test('the Android version is the one the maker names, with the same name', async () => {
  answer({
    'assetlinks.json': named('com.chat.debug', 'com.chat.game', 'com.chat.android'),
    'id=com.chat.game': playPage('Chat Game', 'Chat'),
    'id=com.chat.android': playPage('Chat - Talk &amp; more', 'Chat Mobile'),
  });
  const [found, ...rest] = await otherVersions(onPhone());
  assert.equal(found.id, 'android-com.chat.android');
  assert.equal(found.way, 'container');
  assert.equal(found.warning, null);
  assert.equal(rest.length, 0);
  assert.ok(!asked.some(({ url }) => url.includes('com.chat.debug')));
  const [bank] = await otherVersions(onPhone({ about: 'Finance' }));
  assert.match(bank.warning, /refuse/);
});

test('an Android app nobody vouches for asks the user to check its maker', async () => {
  answer({ 'id=com.chat.ios': playPage('Chat', 'Someone Else') });
  const [found] = await otherVersions(onPhone());
  assert.match(found.warning, /Someone Else/);
  answer({ 'id=com.chat.ios': playPage('Another App', 'Chat FZ-LLC') });
  assert.deepEqual(await otherVersions(onPhone()), []);
});

test('the site in a store entry cannot lead into the own network', async () => {
  const sites = ['https://192.168.1.1/', 'https://localhost/', 'https://printer.local/', 'x'];
  for (const sellerUrl of sites) {
    answer({
      'entity=software': { results: [{ ...phoneApp, sellerUrl }] },
      itunes: { results: [] },
    });
    const [app] = await search('apple', 'chat');
    assert.equal(app.site, null, sellerUrl);
  }
});

test('web versions and similar apps are only offered for the right maker', async () => {
  answer({ flathub: { hits: [linuxApp({ app_id: 'org.kde.kdenlive', name: 'Kdenlive' })] } });
  const word = { name: 'Microsoft Word', maker: 'Microsoft Corporation', site: null };
  assert.equal((await otherVersions(onPhone(word)))[0].way, 'web');
  assert.deepEqual(await otherVersions(onPhone({ ...word, maker: 'Nobody' })), []);
  const film = { way: 'mac', name: 'Final Cut Pro: Create Video', maker: 'Apple' };
  assert.equal((await otherVersions(onPhone(film)))[0].similar, true);
  assert.deepEqual(await otherVersions(onPhone({ ...film, maker: 'Pineapple' })), []);
  for (const [name, maker, url] of webApps) {
    assert.ok(name && maker === maker.toLowerCase(), name);
    assert.equal(new URL(url).protocol, 'https:', name);
  }
  assert.equal(new Set(webApps.map(([name]) => name)).size, webApps.length);
  for (const [name, id] of Object.values(similarApps)) assert.ok(name && id.includes('.'));
});

test('the same question is asked once, and a failed one is asked again', async () => {
  answer({ flathub: { hits: [linuxApp()] } });
  await search('linux', 'chat');
  await search('linux', 'Chat');
  assert.equal(asked.length, 1);
  answer({});
  await assert.rejects(search('linux', 'chat'), /404/);
  await assert.rejects(search('linux', 'chat'), /404/);
  assert.equal(asked.length, 2);
});
