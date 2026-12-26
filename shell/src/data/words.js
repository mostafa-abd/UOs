/**
 * Meanings of words from this computer and from Wiktionary (CC BY-SA 4.0), and translations from
 * MyMemory. Both services are free and need no account. They get the word or the text, and nothing else of this computer.
 */
import { call, system } from '../core/system.js';

const WIKTIONARY = 'https://en.wiktionary.org';
const MEMORY = 'https://api.mymemory.translated.net/get';
/** MyMemory takes 500 bytes at a time, and about 5000 letters a day from one address. */
const MOST_BYTES = 450;
export const MOST_LETTERS = 3000;

/** What the languages are called at MyMemory. */
export const languages = (
  'ar bg bn cs da de el en es fa fi fr he hi hr hu id it ja ko ms nb nl pl pt ro ru sr sv sw th tr ' +
  'uk ur vi zh-CN zh-TW'
).split(' ');
const names = new Intl.DisplayNames('en', { type: 'language' });
export const languageName = (code) =>
  ({ 'zh-CN': 'Chinese (Simplified)', 'zh-TW': 'Chinese (Traditional)', nb: 'Norwegian' })[code] ??
  names.of(code);
/** These are written from right to left. */
export const isRightToLeft = (code) => ['ar', 'fa', 'he', 'ur'].includes(code);

const signs = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };

/** The plain words of a piece of a page. The result is text and has to be escaped like any other. */
export const plainText = (html) =>
  html
    .replace(/<(style|script)\b[^]*?<\/\1>/gi, '')
    .replace(/<[^>]*>/g, '')
    .replace(/&(?:#x([\da-f]{1,6})|#(\d{1,7})|(\w+));/gi, (all, hex, number, name) => {
      if (name) return signs[name.toLowerCase()] ?? all;
      const code = hex ? parseInt(hex, 16) : Number(number);
      return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '';
    })
    .replace(/\s+/g, ' ')
    .trim();

/**
 * The page of Wiktionary as [{ language, parts: [{ kind, meanings: [{ text, examples }] }] }], in
 * the order of the page, with English first.
 */
export function readMeanings(answer) {
  const found = new Map();
  for (const { language, partOfSpeech: kind, definitions } of Object.values(answer).flat()) {
    const meanings = [];
    for (const { definition, examples = [] } of definitions ?? []) {
      const text = plainText(definition ?? '');
      if (!text || meanings.some((one) => one.text === text)) continue;
      meanings.push({ text, examples: examples.map(plainText).filter(Boolean).slice(0, 2) });
    }
    if (!meanings.length) continue;
    if (!found.has(language)) found.set(language, []);
    found.get(language).push({ kind, meanings });
  }
  return [...found]
    .map(([language, parts]) => ({ language, parts }))
    .sort((a, b) => (b.language === 'English') - (a.language === 'English'));
}

async function ask(url) {
  const { status, text } = await call('web.fetch', url);
  if (status === 404) return null;
  if (status !== 200) throw new Error(`The service answered ${status}`);
  return JSON.parse(text);
}

export async function lookUp(word) {
  const answer = await ask(
    `${WIKTIONARY}/api/rest_v1/page/definition/${encodeURIComponent(word.replaceAll(' ', '_'))}`,
  );
  return answer ? readMeanings(answer) : [];
}

/** For the preview, which has no computer behind it. */
const SAMPLE = {
  word: 'book',
  parts: [
    {
      kind: 'noun',
      meanings: [
        {
          text: 'a written work or composition that has been published',
          examples: ['I am reading a good book on economics'],
        },
      ],
    },
  ],
  same: ['volume'],
  arabic: ['كتاب'],
  english: [],
};

/** What this computer knows by itself, or null when that is nothing. See system/src/lookup.rs. */
export async function lookHere(word) {
  if (!system) return word.toLowerCase() === SAMPLE.word ? SAMPLE : null;
  const answer = await call('word.look', word);
  const { parts, same, arabic, english } = answer;
  return [parts, same, arabic, english].some((list) => list.length) ? answer : null;
}

/** Words that start like this one. */
export async function suggest(start) {
  const query = new URLSearchParams({ action: 'opensearch', search: start, limit: 12 });
  const answer = await ask(`${WIKTIONARY}/w/api.php?${query}&format=json`);
  return Array.isArray(answer?.[1]) ? answer[1].filter((word) => typeof word === 'string') : [];
}

const bytes = (text) => new TextEncoder().encode(text).length;

/** Cuts a text into pieces that are short enough, best after a sentence, else after a word. */
export function pieces(text, most = MOST_BYTES) {
  const cut = (part, ways) => {
    if (bytes(part) <= most) return [part];
    const [way, ...rest] = ways;
    const list = [];
    for (const bit of part.split(way)) {
      if (list.length && bytes(list.at(-1) + bit) <= most) list[list.length - 1] += bit;
      else list.push(...(rest.length ? cut(bit, rest) : [bit]));
    }
    return list;
  };
  return text
    .split(/(\n+)/)
    .flatMap((part) => cut(part, [/(?<=[.!?。！？؟]\s*)(?=\S)/u, /(?<=\s)/u, /(?:)/u]));
}

/** The answer to one piece, or why there is none. */
export function readTranslation({ responseData: data, responseStatus: status }) {
  const text = data?.translatedText ?? '';
  if (Number(status) === 429 || /^MYMEMORY WARNING/.test(text))
    throw new Error('The free translations for today have been used. Try again tomorrow');
  if (Number(status) !== 200 || !text)
    throw new Error('MyMemory could not translate this. Choose the language of the text');
  return { text: plainText(text), from: data.detectedLanguage ?? '' };
}

/** { text, from } where `from` is the language that was found, when none was chosen. */
export async function translate(text, from, to) {
  const done = [];
  let found = '';
  for (const piece of pieces(text)) {
    if (!piece.trim()) {
      done.push(piece);
      continue;
    }
    // Only the machine is asked. What strangers once typed is often about something else.
    const query = new URLSearchParams({
      ...{ q: piece.trim(), langpair: `${from || found || 'autodetect'}|${to}` },
      ...{ mt: 1, onlyprivate: 1 },
    });
    const answer = await ask(`${MEMORY}?${query}`);
    const read = readTranslation(answer ?? {});
    if (read.from && languages.includes(read.from)) found = read.from;
    done.push(/\s$/.test(piece) ? `${read.text} ` : read.text);
  }
  return { text: done.join('').trim(), from: found };
}
