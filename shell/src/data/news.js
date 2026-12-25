/** What is new in a version, read from CHANGELOG.md. The package brings that file. */

/** [{ version, date, groups: [{ name, items }] }], the newest first. */
export function readNews(text) {
  const all = [];
  for (const line of (text ?? '').split('\n')) {
    const head = line.match(/^## \[?([^\]\s]+)\]?(?:\([^)]*\))?(?: - (\S+))?/);
    const group = line.match(/^### (.+)/);
    const item = line.match(/^( *)- (.+)/);
    if (head) all.push({ version: head[1], date: head[2] ?? '', groups: [] });
    else if (!all.length) continue;
    else if (group) all.at(-1).groups.push({ name: group[1].trim(), items: [] });
    // A point below another one belongs to it.
    else if (item && all.at(-1).groups.length) all.at(-1).groups.at(-1).items.push(item[2].trim());
  }
  return all.filter(({ groups }) => groups.some(({ items }) => items.length));
}

const partsOf = (version) => version.split('+')[0].split('.').map(Number);
const isAfter = (one, other) => {
  const [a, b] = [partsOf(one), partsOf(other)];
  const at = a.findIndex((part, i) => part !== b[i]);
  return at >= 0 && a[at] > (b[at] ?? 0);
};

/**
 * The parts that came between two versions. A build in between two releases ("0.2.0+git…") has
 * what stands under "Unreleased" too. Without anything newer, it is the newest part.
 */
export function newsBetween(news, from, to) {
  const isBuild = to.includes('+');
  const found = news.filter(({ version }) =>
    /^\d/.test(version) ? isAfter(version, from) && !isAfter(version, to) : isBuild,
  );
  const released = news.filter(({ version }) => /^\d/.test(version) && !isAfter(version, to));
  return found.length ? found : (released.length ? released : news).slice(0, 1);
}

/** "**Office**: four `programs`" without the marks, in parts: [{ text, strong }]. */
export const wordsOf = (text) =>
  text
    .replaceAll(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replaceAll('`', '')
    .split('**')
    .map((part, i) => ({ text: part, strong: i % 2 === 1 }))
    .filter((part) => part.text);
