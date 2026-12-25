/** Notes as files of other programs, and back: Markdown, HTML and plain text. There is no DOM here. */
import { esc } from '../core/dom.js';
import { DEEPEST, linesOf, picturesIn, plainLines, textOf, toHtml } from '../core/note-text.js';
import { titleOf } from './notes.js';

/** The folder beside a file with the pictures of its notes. */
export const PICTURES = 'pictures';
export const kinds = {
  pdf: { name: 'PDF', end: 'pdf' },
  markdown: { name: 'Markdown', end: 'md' },
  html: { name: 'Web Page', end: 'html' },
  text: { name: 'Text', end: 'txt' },
};
export const canRead = (name) => /\.(md|markdown|mdown|txt|text|html?|xhtml)$/i.test(name);

/* ---------- Names ---------- */

/** A name that every disk takes. */
export const fileName = (text) =>
  text
    .replace(/[/\\:*?"<>|\p{Cc}]/gu, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^\.+/, '')
    .slice(0, 80)
    .trim() || 'Note';

/** A name for each note, and none twice, also where "A" and "a" are the same. */
export function fileNames(notes, end) {
  const used = new Set();
  return notes.map((note) => {
    const base = fileName(titleOf(note));
    let name = base;
    for (let count = 2; used.has(name.toLowerCase()); count++) name = `${base} ${count}`;
    used.add(name.toLowerCase());
    return `${name}.${end}`;
  });
}

/* ---------- Writing ---------- */

const SIGNS = { b: ['**', '**'], i: ['*', '*'], u: ['<u>', '</u>'], s: ['~~', '~~'] };

/** Signs that would mean something in Markdown. A link stays one that can be clicked. */
const plainText = (text) =>
  text
    .split(/(\bhttps?:\/\/\S+)/)
    .map((part, i) => (i % 2 ? part : part.replace(/[\\`*_~[\]<>|]/g, '\\$&')))
    .join('');
const plainStart = (text) =>
  text.replace(/^(\s*)([#+-])(?=\s|$)/, '$1\\$2').replace(/^(\s*\d{1,9})([.)])(?=\s|$)/, '$1\\$2');

/** The signs stand at the words and not at the spaces around them, or nobody reads them. */
const written = (runs) =>
  runs
    .map((run) => {
      const [, before, text, after] = /^(\s*)(.*?)(\s*)$/s.exec(run.text);
      if (!text) return run.text;
      const marks = Object.entries(SIGNS).filter(([mark]) => run[mark]);
      const open = marks.map(([, [sign]]) => sign).join('');
      const close = marks
        .map(([, [, sign]]) => sign)
        .reverse()
        .join('');
      return `${before}${open}${plainText(text)}${close}${after}`;
    })
    .join('');

export function toMarkdown(note, address = (name) => `${PICTURES}/${name}`) {
  const lines = linesOf(note);
  const isList = ({ kind }) => ['bullet', 'number', 'check'].includes(kind);
  const numbers = [];
  const out = lines.map((line, at) => {
    const { kind, runs, level = 0, done, name } = line;
    if (kind !== 'number') numbers.length = isList(line) ? level : 0;
    if (kind === 'picture') return `![](${address(name)})`;
    const text = written(runs);
    if (kind === 'head') return `# ${text}`;
    if (kind === 'subhead') return `## ${text}`;
    if (kind === 'text') {
      // Two spaces at the end of a line keep the next one on a line of its own.
      const next = lines[at + 1];
      const goesOn = text.trim() && next?.kind === 'text' && next.runs.length;
      return plainStart(text) + (goesOn ? '  ' : '');
    }
    const space = '    '.repeat(level);
    if (kind === 'check') return `${space}- [${done ? 'x' : ' '}] ${text}`;
    if (kind === 'bullet') return `${space}- ${text}`;
    numbers.length = level + 1;
    numbers[level] = (numbers[level] ?? 0) + 1;
    return `${space}${numbers[level]}. ${text}`;
  });
  // A list, a heading or a picture would swallow the text right below it.
  const spaced = out.flatMap((text, at) => {
    const [now, next] = [lines[at], lines[at + 1]];
    const isBlank = (line) => line.kind === 'text' && !line.runs.length;
    const needs =
      next &&
      !isBlank(now) &&
      !isBlank(next) &&
      !(now.kind === 'text' && next.kind === 'text') &&
      !(isList(now) && isList(next));
    return needs ? [text, ''] : [text];
  });
  return `${spaced.join('\n').trimEnd()}\n`;
}

export const toText = (note) => `${plainLines(note).join('\n').trimEnd()}\n`;

const LOOK =
  'body{max-width:44em;margin:2em auto;padding:0 1em;font:16px/1.5 system-ui,sans-serif;overflow-wrap:anywhere}';
const PARTS =
  'h2{font-size:1.5em;margin:.6em 0 .3em}h3{font-size:1.2em;margin:.6em 0 .3em}ul,ol{margin:.2em 0}img{max-width:100%}ul.checks{list-style:"☐  "}ul.checks>.done{list-style-type:"☑  "}article+article{break-before:page}';

const partOf = (note, address) =>
  `<article dir="auto">${toHtml(note, address).replace(/ data-picture="[^"]*"/g, '')}</article>`;

/** A whole page with one note. */
export const toWebPage = (note, address = (name) => `${PICTURES}/${name}`) =>
  `<!doctype html>\n<html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${esc(titleOf(note))}</title><style>${LOOK}${PARTS}</style></head><body>${partOf(note, address)}</body></html>\n`;

/** All notes for one PDF, each on a page of its own. The computer knows where the pictures are. */
export const toPrint = (notes) =>
  `<style>${PARTS}</style>${notes.map((note) => partOf(note, (name) => `note-picture:${name}`)).join('')}`;

/** What is written for a list of notes: { files: [{ name, text }], pictures }. */
export function filesOf(notes, kind) {
  const write = { markdown: toMarkdown, html: toWebPage, text: toText }[kind];
  const names = fileNames(notes, kinds[kind].end);
  return {
    files: notes.map((note, at) => ({ name: names[at], text: write(note) })),
    // Plain text has no place for them, but they are not left behind.
    pictures: [...new Set(notes.flatMap(picturesIn))],
  };
}

/* ---------- Reading Markdown ---------- */

const INLINE =
  /\\([!-/:-@[-`{-~])|!\[([^\]]*)\]\(([^()\s]*(?:\([^()\s]*\)[^()\s]*)*)(?:\s+"[^"]*")?\)|\[([^\]]*)\]\(([^()\s]*(?:\([^()\s]*\)[^()\s]*)*)(?:\s+"[^"]*")?\)|<(https?:\/\/[^<>\s]+)>|<(\/?)(u|b|i|s|strong|em|del)>|<br\s*\/?>|(`+)(.+?)\9(?!`)|(https?:\/\/[^\s<>]+)|(\*\*|__|~~)|([*_])|([^\\!<`[*_~h]+)|([\s\S])/gi;
const TAGS = { u: 'u', b: 'b', strong: 'b', i: 'i', em: 'i', s: 's', del: 's' };

/** One line with its marks. `pictures` gets the pictures inside it. */
function readRuns(text, pictures) {
  const runs = [];
  let marks = {};
  const add = (part) => {
    if (part) runs.push({ text: part, ...marks });
  };
  const has = (sign, from) => text.indexOf(sign, from) >= 0;
  for (const found of text.matchAll(INLINE)) {
    const [whole, kept, alt, picture, label, link, page, slash, tag] = found;
    const [code, address, pair, single] = [found[10], found[11], found[12], found[13]];
    const end = found.index + whole.length;
    const before = text[found.index - 1] ?? ' ';
    const after = text[end] ?? ' ';
    if (kept) add(kept);
    else if (picture !== undefined) pictures.push({ address: picture, alt });
    else if (link !== undefined) add(!label || label === link ? link : `${label} (${link})`);
    else if (page ?? address) add(page ?? address);
    else if (tag) marks = { ...marks, [TAGS[tag.toLowerCase()]]: !slash };
    else if (/^<br/i.test(whole)) add(' ');
    else if (code) add(code);
    else if (pair || single) {
      const mark = pair === '~~' ? 's' : pair ? 'b' : 'i';
      // Two stars around a number mean to multiply, and a_name_like_this has no marks.
      const isWord = /[\p{L}\p{N}]/u;
      const isInside = whole.startsWith('_') && isWord.test(before) && isWord.test(after);
      const opens = !marks[mark] && /\S/.test(after) && has(whole, end);
      const closes = marks[mark] && /\S/.test(before);
      if (!isInside && (opens || closes)) marks = { ...marks, [mark]: !marks[mark] };
      else add(whole);
    } else add(whole);
  }
  return runs;
}

/**
 * Markdown as { text, format, pictures }. The pictures stand in the text as `![](n)`, where n is
 * their place in the list of { address, alt }, until somebody has brought them in.
 */
export function fromMarkdown(source) {
  const lines = [];
  const pictures = [];
  let fence = '';
  for (const raw of source
    .replace(/^\uFEFF/, '')
    .replace(/\r\n?/g, '\n')
    .split('\n')) {
    const mark = /^ {0,3}(`{3,}|~{3,})/.exec(raw)?.[1] ?? '';
    if (fence ? mark.startsWith(fence) : mark) {
      fence = fence ? '' : mark;
      continue;
    }
    if (fence) {
      lines.push({ kind: 'text', runs: raw ? [{ text: raw }] : [] });
      continue;
    }
    // The line below a heading of the older form, and one that only divides.
    if (/^=+\s*$/.test(raw) && lines.at(-1)?.kind === 'text' && lines.at(-1).runs.length) {
      lines.at(-1).kind = 'head';
      continue;
    }
    if (/^ {0,3}([-*_])(\s*\1){2,}\s*$/.test(raw)) {
      if (lines.at(-1)?.runs.length) lines.push({ kind: 'text', runs: [] });
      continue;
    }
    const inside = [];
    const [, space, head, bullet, number, box, rest] =
      /^([ \t]*)(?:(#{1,6}) +|([-*+])[ \t]+|(\d{1,9})[.)][ \t]+)?(\[[ xX]\][ \t]+)?(.*?)\s*$/s.exec(
        raw.replace(/^(?: {0,3}> ?)+/, ''),
      );
    const depth = space.replaceAll('\t', '    ').length;
    let line = { kind: 'text' };
    const text = head || !box || !bullet ? `${box ?? ''}${rest}` : rest;
    if (head) line = { kind: head.length === 1 ? 'head' : 'subhead' };
    else if (bullet || number) {
      const level = levelOf(lines, depth);
      line = { kind: number ? 'number' : box ? 'check' : 'bullet', level, depth };
      if (box && bullet) line.done = /x/i.test(box);
    }
    line.runs = readRuns(head ? text.replace(/\s+#+$/, '') : text, inside);
    const isOnlyPicture = inside.length && !line.runs.some((run) => run.text.trim());
    if (!isOnlyPicture) lines.push(line);
    for (const picture of inside)
      lines.push({ kind: 'picture', name: `${pictures.push(picture) - 1}`, runs: [] });
  }
  while (lines.length && lines.at(-1).kind === 'text' && !lines.at(-1).runs.length) lines.pop();
  return { text: textOf(lines), format: 1, pictures };
}

/** Some programs move a list in by two spaces and some by four, so the lines above decide. */
function levelOf(lines, depth) {
  for (let at = lines.length - 1; at >= 0; at--) {
    const line = lines[at];
    if (line.depth == null) {
      if (line.kind === 'text' && !line.runs.length) continue;
      break;
    }
    if (depth >= line.depth + 2) return Math.min(DEEPEST, line.level + 1);
    if (depth > line.depth - 2) return line.level;
  }
  return 0;
}

/** Puts the names of the pictures into the text. One that is missing leaves its description. */
export function withPictures({ text, format, pictures }, names) {
  const lines = text.split('\n').map((line) => {
    const at = /^!\[\]\((\d+)\)$/.exec(line)?.[1];
    if (at === undefined || !pictures[at]) return line;
    if (names[at]) return `![](${names[at]})`;
    const { alt } = pictures[at];
    return textOf([{ kind: 'text', runs: [{ text: alt ? `[${alt}]` : '[Picture]' }] }]);
  });
  return { text: lines.join('\n'), format };
}

/** Where a picture of a file lies: a path beside the file, or null for one of the internet. */
export function picturePath(address, folder) {
  if (/^[a-z][\w+.-]*:|^\/\//i.test(address) || !address) return null;
  let path;
  try {
    path = decodeURIComponent(address.replace(/[?#].*$/, ''));
  } catch {
    path = address;
  }
  // Nothing outside of the folder of the file is taken, or a file could fetch any picture.
  const parts = path.split('/').filter((part) => part && part !== '.');
  if (path.startsWith('/') || parts.includes('..') || !parts.length) return null;
  return [folder, ...parts].filter(Boolean).join('/');
}
