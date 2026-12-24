/**
 * Turns a live element into a picture, using an SVG that holds a copy of it. The genie
 * effect and the dock need a picture, because a page cannot be bent.
 */
let sheet;

function readRules(rules) {
  return [...rules]
    .map((rule) => {
      if (rule instanceof CSSImportRule)
        return rule.styleSheet && readRules(rule.styleSheet.cssRules);
      // Inside the picture, "screen width" is the width of the window. Decide here instead.
      if (rule instanceof CSSMediaRule)
        return matchMedia(rule.conditionText).matches && readRules(rule.cssRules);
      if (rule instanceof CSSKeyframesRule || rule instanceof CSSFontFaceRule) return '';
      return rule.cssText;
    })
    .filter(Boolean)
    .join('\n');
}

const toDataUrl = (blob) =>
  new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.readAsDataURL(blob);
  });

/** A picture cannot load files, so the font goes in with it. */
async function readFont() {
  for (const styles of document.styleSheets) {
    const find = (list) => {
      for (const rule of list) {
        if (rule instanceof CSSFontFaceRule) return rule;
        const inner =
          rule instanceof CSSImportRule && rule.styleSheet && find(rule.styleSheet.cssRules);
        if (inner) return inner;
      }
    };
    const rule = find(styles.cssRules);
    if (!rule) continue;
    const [, url] = rule.style.getPropertyValue('src').match(/url\("?([^")]+)"?\)/);
    const base = rule.parentStyleSheet.href ?? location.href;
    const data = await toDataUrl(await (await fetch(new URL(url, base))).blob());
    return `@font-face{font-family:Inter;font-weight:100 900;src:url(${data})}`;
  }
  return '';
}

const loadSheet = () =>
  (sheet ??= Promise.all(
    [...document.styleSheets].map((styles) => readRules(styles.cssRules)),
  ).then(async (rules) => (await readFont().catch(() => '')) + rules.join('\n')));

/** Forgets the styles after a change, and reads them again when there is time for it. */
export function resetSnapshots() {
  sheet = undefined;
  // The first picture with a new font can come out in another one, so make a small one early.
  const warmUp = () => snapshot(document.querySelector('#app-menu')).catch(() => {});
  (globalThis.requestIdleCallback ?? setTimeout)(warmUp);
}

/** A copy without ids, so that it never answers for the original. */
export function copyOf(element) {
  const copy = element.cloneNode(true);
  const fields = element.querySelectorAll('input, textarea, select');
  copy.querySelectorAll('input, textarea, select').forEach((field, i) => {
    if (field.tagName === 'TEXTAREA') field.textContent = fields[i].value;
    else field.setAttribute('value', fields[i].value);
  });
  // Drawn icons point at their own gradients by id, so only plain elements lose theirs.
  copy.querySelectorAll('[id]:not(svg *)').forEach((node) => node.removeAttribute('id'));
  copy.style.cssText = '';
  copy.inert = true;
  return copy;
}

export async function snapshot(element, background = '') {
  const width = element.offsetWidth;
  const height = element.offsetHeight;
  const ratio = Math.min(devicePixelRatio, 2);
  const css = await loadSheet();
  const copy = copyOf(element);
  // Nothing is fetched for a picture, so an icon that still needs that is an empty tile there.
  copy.querySelectorAll('.app-picture').forEach((part) => part.remove());
  copy.style.cssText = 'left:0;top:0;width:100%;height:100%;margin:0;box-shadow:none';
  const body = document.createElement('body');
  body.className = document.body.className;
  body.style.cssText = `position:relative;width:${width}px;height:${height}px;background:${background || 'none'};border-radius:var(--window-radius);overflow:hidden`;
  body.append(copy);
  const markup = new XMLSerializer().serializeToString(body);
  const root = document.documentElement;
  const scheme = getComputedStyle(root).colorScheme.includes(' ')
    ? matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light'
    : getComputedStyle(root).colorScheme;
  const style =
    `${root.style.cssText};--frost-size:${innerWidth}px ${innerHeight}px;color-scheme:${scheme}`.replaceAll(
      '"',
      "'",
    );
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width * ratio}" height="${height * ratio}" viewBox="0 0 ${width} ${height}" style="${style}"><style><![CDATA[${css}]]></style><foreignObject width="${width}" height="${height}">${markup}</foreignObject></svg>`;
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();
  const canvas = document.createElement('canvas');
  canvas.width = width * ratio;
  canvas.height = height * ratio;
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas;
}
