import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addPictures, logoIn } from '../stores/microsoft-pictures.js';

const details = (Url, ImageType = 'logo') => ({
  Payload: {
    Images: [
      { ImageType: 'screenshot', Url: 'https://x' },
      { ImageType, Url },
    ],
  },
});

test('the logo of an app is asked for in a small size, and only at the sites of the store', () => {
  assert.equal(
    logoIn(details('https://images-eds-ssl.xboxlive.com/image?url=a.b-&format=source')),
    'https://images-eds-ssl.xboxlive.com/image?url=a.b-&format=png&w=200&h=200',
  );
  assert.equal(
    logoIn(details('https://store-images.s-microsoft.com/image/apps.1.2')),
    'https://store-images.s-microsoft.com/image/apps.1.2?w=200&h=200',
  );
  for (const url of [
    'http://store-images.microsoft.com/a',
    'https://evil.example/a.png',
    'https://store-images.microsoft.com.evil.example/a',
    'x',
    undefined,
  ])
    assert.equal(logoIn(details(url)), null, url);
  assert.equal(logoIn(details('https://store-images.microsoft.com/a', 'hero')), null);
  assert.equal(logoIn({}), null);
});

test('apps get their pictures, and an app that cannot be asked stays without one', async () => {
  const asked = [];
  const ask = async (url) => {
    asked.push(url);
    if (url.includes('BAD')) throw new Error('500');
    return details('https://store-images.microsoft.com/a');
  };
  const apps = [
    { id: 'microsoft-GOOD', image: null },
    { id: 'microsoft-BAD', image: null },
  ];
  const [good, bad] = await addPictures(apps, ask);
  assert.match(good.image, /w=200/);
  assert.equal(bad.image, null);
  await addPictures(apps, ask);
  assert.equal(asked.length, 3);
});
