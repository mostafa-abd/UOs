/** What the services of the menu bar can do with a text. */

/** The address of a search has room for a few sentences. */
const MOST_IN_SEARCH = 400;

/** Letters of every script count, and a sign alone is no word. */
const WORD = /[\p{L}\p{N}][\p{L}\p{M}\p{N}'’_\-.]*/gu;

/** Letters are what people see as one, such as an emoji with a skin tone. */
export function countOf(text) {
  const letters = [...new Intl.Segmenter().segment(text.replace(/\r?\n/g, ''))].length;
  return {
    words: text.match(WORD)?.length ?? 0,
    letters,
    lines: text.trim() ? text.trim().split('\n').length : 0,
  };
}

/** The words to look up, or null for a whole sentence. */
export function wordIn(text) {
  const word = text.trim().replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{M}\p{N}]+$/gu, '');
  return word && word.length <= 60 && word.split(/\s+/).length <= 3 ? word : null;
}

export const searchFor = (text) => {
  const words = [...text.trim().replace(/\s+/g, ' ')];
  return words.slice(0, MOST_IN_SEARCH).join('');
};
