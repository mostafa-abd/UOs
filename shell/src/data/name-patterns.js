/**
 * Patterns for names, such as "*.png", that installed apps use to say which files they open. They
 * come from any app, so nothing here takes long for an odd one: a pattern is never made into a
 * regular expression.
 */

/** "[pP]" is one letter out of two, and "[!a]" any but this one. Large and small letters are equal. */
function read(pattern) {
  const parts = [];
  const letters = [...pattern.toLowerCase()];
  for (let i = 0; i < letters.length; i++) {
    const letter = letters[i];
    const end = letter === '[' ? letters.indexOf(']', i + 2) : -1;
    if (letter === '*') {
      if (parts.at(-1) !== '*') parts.push('*');
    } else if (letter === '?') parts.push(() => true);
    else if (end > 0) {
      const isNot = ['!', '^'].includes(letters[i + 1]) && end > i + 2;
      const inside = letters.slice(i + (isNot ? 2 : 1), end);
      const has = (one) =>
        inside.some(
          (from, at) =>
            from === one ||
            (inside[at + 1] === '-' && inside[at + 2] && from <= one && one <= inside[at + 2]),
        );
      parts.push((one) => has(one) !== isNot);
      i = end;
    } else {
      const same = letter === '\\' && i + 1 < letters.length ? letters[++i] : letter;
      parts.push((one) => one === same);
    }
  }
  return parts;
}

/** Goes back only to the last star, so the time grows with the length and not faster. */
function matches(parts, letters) {
  let [at, part, star, from] = [0, 0, -1, 0];
  while (at < letters.length) {
    if (parts[part] === '*') [star, from] = [part++, at];
    else if (parts[part]?.(letters[at])) (at++, part++);
    else if (star < 0) return false;
    else [part, at] = [star + 1, ++from];
  }
  while (parts[part] === '*') part++;
  return part === parts.length;
}

const SIMPLE = /^\*(\.[^*?[\]\\]+)$/;

/**
 * A question for entries: does the name fit one of the patterns? With `plain`, a name without an
 * end fits as well. Nothing means that every file does.
 */
export function fitsNames(patterns, plain = false) {
  if (!patterns.length && !plain) return null;
  if (patterns.some((pattern) => ['*', '*.*'].includes(pattern))) return null;
  const ends = new Set();
  const others = [];
  for (const pattern of patterns) {
    const end = pattern.toLowerCase().match(SIMPLE)?.[1];
    if (end) ends.add(end);
    else others.push(read(pattern));
  }
  return ({ name }) => {
    const small = name.toLowerCase();
    for (let at = small.indexOf('.'); at >= 0; at = small.indexOf('.', at + 1))
      if (ends.has(small.slice(at))) return true;
    if (plain && !small.includes('.')) return true;
    const letters = [...small];
    return others.some((parts) => matches(parts, letters));
  };
}

/** The end that a new file gets, when the filter leaves no choice: ".png" for "*.[pP][nN][gG]". */
export function endOfNames(patterns) {
  if (patterns.length !== 1) return '';
  const plain = patterns[0]
    .toLowerCase()
    .replace(/\[(.)(.)\]/gu, (all, one, two) => (one === two ? one : all));
  return plain.match(/^\*(\.[^*?[\]\\.\s/]+)$/)?.[1] ?? '';
}
