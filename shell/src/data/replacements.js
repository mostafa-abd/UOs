/** Short words that turn into longer ones while typing. The same rules are in system/src/replace.rs. */

const isWord = (letter) => /[\p{L}\p{N}_]/u.test(letter ?? '');
const withCapital = (text) => text.replace(/^./u, (first) => first.toUpperCase());

/** `before` is the text up to the cursor. Answers with what goes away and what comes, or null. */
export function replacementAt(before, rules) {
  const letters = [...before];
  const end = letters.at(-1);
  if (!end || isWord(end)) return null;
  const rest = letters.slice(0, -1).join('');
  for (const { from, to } of rules) {
    if (!from || !to) continue;
    const capital = withCapital(from);
    const word = [from, capital].find((one) => rest.endsWith(one));
    if (!word) continue;
    if (isWord([...from][0]) && isWord([...rest.slice(0, -word.length)].at(-1))) continue;
    return { gone: word + end, text: (word === from ? to : withCapital(to)) + end };
  }
  return null;
}

/** Only what the computer takes too: words without spaces, and one line of text. */
export const goodRules = (rules) =>
  rules
    .map(({ from, to }) => ({
      from: from.trim().replace(/\s+/gu, '').slice(0, 40),
      to: to.trim().replace(/\s+/gu, ' ').slice(0, 500),
    }))
    .filter(({ from, to }) => from && to && from !== to)
    .slice(0, 200);
