/** Lines of text for a canvas, which cannot break them by itself. */

/** True when the first letter that has a direction is Arabic or Hebrew. */
export const isRightToLeft = (text) =>
  /^[^\p{L}]*[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufefc]/u.test(text);

/** What a person sees as one letter, so no emoji and no accent is cut apart. */
const letters = (text) =>
  globalThis.Intl?.Segmenter
    ? [...new Intl.Segmenter().segment(text)].map(({ segment }) => segment)
    : [...text];

/** How many letters fit, found by halving. */
function fitting(list, end, width, measure) {
  let [low, high] = [0, list.length];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (measure(list.slice(0, middle).join('') + end) <= width) low = middle;
    else high = middle - 1;
  }
  return low;
}

export function shorten(text, width, measure) {
  if (measure(text) <= width) return text;
  const list = letters(text);
  return `${list
    .slice(0, fitting(list, '…', width, measure))
    .join('')
    .trimEnd()}…`;
}

/** Breaks text into at most `most` lines. What does not fit any more ends in "…". */
export function toLines(text, width, most, measure) {
  const lines = [];
  for (const part of text.trim().split(/\n+/)) {
    let line = '';
    const words = part.split(/\s+/).filter(Boolean);
    while (words.length) {
      const longer = line ? `${line} ${words[0]}` : words[0];
      if (measure(longer) <= width) {
        line = longer;
        words.shift();
      } else if (line) {
        lines.push(line);
        line = '';
      } else {
        // A word that is wider than the line, such as an address.
        const list = letters(words[0]);
        const count = Math.max(1, fitting(list, '', width, measure));
        lines.push(list.slice(0, count).join(''));
        words[0] = list.slice(count).join('');
        if (!words[0]) words.shift();
      }
      if (lines.length > most) break;
    }
    if (line) lines.push(line);
    if (lines.length > most) break;
  }
  if (lines.length <= most) return lines;
  const last = `${lines[most - 1]} ${lines[most]}`;
  const cut = shorten(last, width, measure);
  return [...lines.slice(0, most - 1), cut.endsWith('…') ? cut : `${cut}…`];
}
