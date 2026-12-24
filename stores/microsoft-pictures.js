/**
 * The search of the Microsoft Store names apps without their pictures. The page of each app has
 * one, so it is asked for the few that are shown. Results never wait long for this.
 */
const PAGE = 'https://storeedgefd.dsx.mp.microsoft.com/v9.0/products';
const WAIT = 4000;
/** Each question is a program of its own on Universal OS, so only a few run at once. */
const AT_ONCE = 4;

const known = new Map();

/** Logos are up to 2160 points wide. Both of their sites also give small ones. */
function smaller(address) {
  if (!URL.canParse(address)) return null;
  const url = new URL(address);
  if (url.protocol !== 'https:') return null;
  if (url.hostname === 'images-eds-ssl.xboxlive.com') url.searchParams.set('format', 'png');
  else if (!/^store-images\.(s-)?microsoft\.com$/.test(url.hostname)) return null;
  url.searchParams.set('w', '200');
  url.searchParams.set('h', '200');
  return url.href.replace(/["'<>]/g, encodeURIComponent);
}

export function logoIn(details) {
  const pictures = details?.Payload?.Images;
  const logo = (Array.isArray(pictures) ? pictures : []).find(
    ({ ImageType }) => String(ImageType).toLowerCase() === 'logo',
  );
  return logo ? smaller(logo.Url) : null;
}

/** Adds `image` to each app that has one. `ask` fetches JSON. */
export async function addPictures(apps, ask) {
  const work = apps.filter(({ id }) => !known.has(id));
  const helpers = Array.from({ length: AT_ONCE }, async () => {
    for (let app = work.shift(); app; app = work.shift()) {
      const number = app.id.replace('microsoft-', '');
      const question = `${PAGE}/${number}?market=US&locale=en-us&deviceFamily=Windows.Desktop`;
      const logo = await ask(question).then(logoIn, () => undefined);
      // An app without a logo is not asked for again. A site that did not answer is.
      if (logo !== undefined) known.set(app.id, logo);
    }
  });
  let timer;
  await Promise.race([
    Promise.all(helpers),
    new Promise((done) => (timer = setTimeout(done, WAIT))),
  ]);
  clearTimeout(timer);
  return apps.map((app) => ({ ...app, image: known.get(app.id) ?? app.image }));
}
