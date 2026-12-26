/**
 * Notes that go through an account: what is sent, what is brought, and how the two come together.
 * There is no DOM and no server here. The program behind the shell (system/src/online/notes.rs) has
 * `there`, the notes of the account as { uid, mark, title, text, changed, made, more, conflict }. Here
 * are the notes of the person, and for each one that goes out a link:
 *
 *   uid → { id, sent, own, gone }
 *
 * `sent` stands for the text that both sides had last, and `own` for what the note here was made
 * into then. So it is known which side changed. A locked note has no text for the server, ever.
 */
import { esc } from '../core/dom.js';
import { linesOf, textOf } from '../core/note-text.js';
import { fromMarkdown, toMarkdown, withPictures } from './note-files.js';
import { isEmpty, newId, titleOf } from './notes.js';

/** What stands for a picture on the other side. The picture itself stays here. */
const PICTURE = '[Picture]';
/** When so many go at once and none is left, the place there is another one, and nobody deleted. */
const MANY = 5;

/** Short and always the same for the same text. It only answers whether a text changed. */
export function hashOf(text) {
  let [a, b] = [0xdeadbeef, 0x41c6ce57];
  for (let at = 0; at < text.length; at++) {
    const code = text.charCodeAt(at);
    a = Math.imul(a ^ code, 2654435761);
    b = Math.imul(b ^ code, 1597334677);
  }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909);
  b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
  return `${(b >>> 0).toString(36)}-${(a >>> 0).toString(36)}`;
}

/* ---------- Notes as Mail apps keep them ---------- */

const MARKS = ['b', 'i', 'u', 's'];
const TAGS = { b: 'b', strong: 'b', i: 'i', em: 'i', u: 'u', s: 's', strike: 's', del: 's' };

const runsToHtml = (runs) =>
  runs
    .map((run) =>
      MARKS.reduce(
        (html, mark) => (run[mark] ? `<${mark}>${html}</${mark}>` : html),
        esc(run.text),
      ),
    )
    .join('');

/** The first line stands alone, as iPhone and Mac write it, and each other one in a <div>. */
function toMail(note) {
  const numbers = [];
  return linesOf(note)
    .map(({ kind, runs, level = 0, done }, at) => {
      const isList = ['bullet', 'number', 'check'].includes(kind);
      if (kind !== 'number') numbers.length = isList ? level : 0;
      let sign = '';
      if (kind === 'bullet') sign = '• ';
      if (kind === 'check') sign = done ? '☑ ' : '☐ ';
      if (kind === 'number') {
        numbers.length = level + 1;
        numbers[level] = (numbers[level] ?? 0) + 1;
        sign = `${numbers[level]}. `;
      }
      const isHead = kind === 'head' || kind === 'subhead';
      const html = runsToHtml(isHead ? runs.map((run) => ({ ...run, b: true })) : runs);
      const text = kind === 'picture' ? PICTURE : '&nbsp;'.repeat(level * 2) + sign + html;
      return at ? `<div>${text || '<br>'}</div>` : text;
    })
    .join('');
}

const LETTERS = {
  ...{ amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0', hellip: '…' },
  ...{ ndash: '–', mdash: '—', lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', bull: '•' },
};
const decoded = (text) =>
  text.replace(/&(?:#x([\da-f]{1,6})|#(\d{1,7})|([a-z]+));/gi, (whole, hex, number, name) => {
    if (name) return LETTERS[name.toLowerCase()] ?? whole;
    const code = hex ? parseInt(hex, 16) : Number(number);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : whole;
  });

const BLOCKS = /^(div|p|h[1-6]|li|ul|ol|blockquote|pre|section|article|table|tr|body)$/;
const HIDDEN =
  /<(head|style|script|title)\b[\s\S]*?(?:<\/\1\s*>|$)|<!--[\s\S]*?(?:-->|$)|<![^>]*>/gi;

/** HTML of any program as lines. What is not known here leaves its words. */
function mailLines(html) {
  const lines = [];
  const lists = [];
  const marks = [];
  let line = null;
  let link = null;
  let head = null;
  let isItem = false;
  const start = () => {
    line ??= { kind: 'text', runs: [], ...head, ...itemOf(lists, isItem) };
  };
  const write = (text) => {
    start();
    if (text) line.runs.push({ text, ...Object.fromEntries(marks.map((mark) => [mark, true])) });
  };
  const end = () => {
    if (line) lines.push(line);
    line = null;
  };
  for (const [part, slash, name, more] of html
    .replace(HIDDEN, '')
    .matchAll(/<(\/?)([a-z][\w-]*)((?:"[^"]*"|'[^']*'|[^'">])*)>|[^<]+|</gi)) {
    const tag = name?.toLowerCase();
    if (!tag) {
      let text = decoded(part.replace(/[ \t\r\n\f]+/g, ' '));
      if (!line?.runs.length) text = text.replace(/^ /, '');
      if (text) write(text);
    } else if (tag === 'br') {
      if (!slash) {
        start();
        end();
      }
    } else if (TAGS[tag]) {
      const mark = TAGS[tag];
      if (!slash) marks.push(mark);
      else if (marks.includes(mark)) marks.splice(marks.lastIndexOf(mark), 1);
    } else if (tag === 'a') {
      // The address stays when the words of a link say something else.
      if (!slash) {
        const address = /\bhref\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(more);
        link = { to: decoded(address?.[1] ?? address?.[2] ?? address?.[3] ?? ''), line, from: 0 };
        link.from = line?.runs.length ?? 0;
      } else if (link) {
        const words = (line?.runs ?? [])
          .slice(link.line === line ? link.from : 0)
          .map(({ text }) => text)
          .join('');
        const isSaid = words.replace(/\/$/, '') === link.to.replace(/\/$/, '');
        if (/^(https?|mailto):/i.test(link.to) && !isSaid) write(` (${link.to})`);
        link = null;
      }
    } else if (tag === 'img' || tag === 'object') {
      if (!slash) write(PICTURE);
    } else if (BLOCKS.test(tag)) {
      if (tag === 'li' && isItem && slash && !line) start();
      end();
      if (tag === 'ul' || tag === 'ol') {
        if (slash) lists.pop();
        else lists.push(tag);
        isItem = false;
      }
      if (tag === 'li') isItem = !slash;
      if (/^h[1-6]$/.test(tag)) head = slash ? null : { kind: tag < 'h3' ? 'head' : 'subhead' };
    }
  }
  end();
  return withSigns(lines.map(tidied));
}

const itemOf = (lists, isItem) =>
  isItem &&
  lists.length > 0 && {
    kind: lists.at(-1) === 'ol' ? 'number' : 'bullet',
    level: Math.min(5, lists.length - 1),
  };

/** Runs that look the same are one, and spaces that nobody sees are gone. */
function tidied({ runs, ...line }) {
  const joined = [];
  for (const run of runs) {
    const last = joined.at(-1);
    if (last && MARKS.every((mark) => Boolean(last[mark]) === Boolean(run[mark])))
      last.text += run.text;
    else joined.push({ ...run });
  }
  if (joined.length) joined.at(-1).text = joined.at(-1).text.replace(/ $/, '');
  for (const run of joined) run.text = run.text.replaceAll('\u00a0', ' ');
  return { ...line, runs: joined.filter(({ text }) => text) };
}

/** "☐ " at the start of a line is something to tick off, also when a phone wrote it. */
function withSigns(lines) {
  const numbers = [];
  return lines.map((line) => {
    const [first, ...rest] = line.runs;
    const found = line.kind === 'text' && first && /^( *)(?:([•☐☑])|(\d{1,9})\.) /.exec(first.text);
    const level = found ? Math.min(5, Math.floor(found[1].length / 2)) : 0;
    const number = Number(found?.[3]);
    // A number that does not go on is only a number, and it is not written anew.
    const isNext = !number || number === (numbers[level] ?? 0) + 1;
    if (!found || !isNext) {
      numbers.length = 0;
      return line;
    }
    numbers.length = number ? level + 1 : level;
    if (number) numbers[level] = number;
    const text = first.text.slice(found[0].length);
    const kind = { '•': 'bullet', '☐': 'check', '☑': 'check' }[found[2]] ?? 'number';
    return {
      ...{ kind, level, runs: [...(text ? [{ ...first, text }] : []), ...rest] },
      ...(kind === 'check' && { done: found[2] === '☑' }),
    };
  });
}

/* ---------- Both ways ---------- */

const made = new WeakMap();
/** A note as { title, text } for the server. `way` is "mail" or "cloud". */
export function outward(note, way) {
  const known = made.get(note);
  if (known?.way === way) return known;
  const text = way === 'mail' ? toMail(note) : cloudText(note);
  const out = { way, title: titleOf(note).slice(0, 200), text, hash: hashOf(text) };
  made.set(note, out);
  return out;
}

const cloudText = (note) =>
  toMarkdown({
    format: 1,
    text: textOf(
      linesOf(note).map((line) =>
        line.kind === 'picture' ? { kind: 'text', runs: [{ text: PICTURE }] } : line,
      ),
    ),
  });

/** A text of the server as lines of a note. */
export const inward = (text, way) =>
  way === 'mail' ? mailLines(text) : linesOf(withPictures(fromMarkdown(text), []));

const wordsOf = ({ kind, name, runs }) =>
  kind === 'picture' && name
    ? PICTURE
    : runs
        .map(({ text }) => text)
        .join('')
        .replace(/\s+/g, ' ')
        .trim();
const keyOf = (line) => textOf([line]).trimEnd();

/** Pairs of equal lines, [place in a, place in b], in the order of both. */
function pairs(a, b) {
  const found = [];
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start])
    found.push([start, start++]);
  let [endA, endB] = [a.length, b.length];
  const tail = [];
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) tail.push([--endA, --endB]);
  const [high, wide] = [endA - start, endB - start];
  // A text that is new from top to bottom has nothing to look for, and a long one would take long.
  if (high && wide && high * wide < 4e6) {
    const best = Array.from({ length: high + 1 }, () => new Uint32Array(wide + 1));
    for (let y = high - 1; y >= 0; y--)
      for (let x = wide - 1; x >= 0; x--)
        best[y][x] =
          a[start + y] === b[start + x]
            ? best[y + 1][x + 1] + 1
            : Math.max(best[y + 1][x], best[y][x + 1]);
    for (let y = 0, x = 0; y < high && x < wide;)
      if (a[start + y] === b[start + x]) found.push([start + y++, start + x++]);
      else if (best[y + 1][x] >= best[y][x + 1]) y++;
      else x++;
  }
  return [...found, ...tail.reverse()];
}

/**
 * The text of the server in a note that did not change here. Lines that are the same stay as they
 * are here, with all that the server cannot have, and so do lines and pictures that it never got.
 */
export function merged(note, text, way) {
  const own = linesOf(note);
  const old = inward(outward(note, way).text, way);
  const news = inward(text, way);
  // Which line of `own` became which one there. Blank ones that Markdown needs are nobody's.
  const from = new Map();
  let next = 0;
  own.forEach((line, at) => {
    let to = next;
    while (to < old.length && wordsOf(old[to]) !== wordsOf(line) && !wordsOf(old[to])) to++;
    if (to >= old.length || wordsOf(old[to]) !== wordsOf(line)) return;
    from.set(to, at);
    next = to + 1;
  });
  const sent = new Set(from.values());
  const stays = (at) => own[at].kind === 'picture' || !sent.has(at);
  const same = new Map(pairs(old.map(keyOf), news.map(keyOf)).map(([was, is]) => [is, was]));

  const lines = [];
  let done = 0;
  let fresh = [];
  const goTo = (end) => {
    const gap = own.slice(done, end);
    const changed = gap.filter((_, at) => !stays(done + at));
    // A line that was written anew keeps its kind when the server knows no headings.
    const isEven = way === 'mail' && changed.length === fresh.length;
    fresh.forEach((line, at) => {
      const { kind } = (isEven && changed[at]) || {};
      const isHead = line.kind === 'text' && (kind === 'head' || kind === 'subhead');
      lines.push(
        isHead ? { kind, runs: line.runs.map((run) => ({ ...run, b: undefined })) } : line,
      );
    });
    lines.push(...gap.filter((_, at) => stays(done + at)));
    fresh = [];
    done = end;
  };
  news.forEach((line, at) => {
    const was = same.get(at);
    if (was === undefined) return void fresh.push(line);
    const mine = from.get(was);
    if (mine === undefined || mine < done) return;
    goTo(mine);
    lines.push(own[mine]);
    done = mine + 1;
  });
  goTo(own.length);
  return textOf(lines);
}

/* ---------- Coming together ---------- */

const isOut = (note) => note && !note.deleted && !note.locked && !isEmpty(note);

/**
 * Compares both sides. The answer has the new `notes` and `links`, which are kept first, what is then
 * asked of the server: [{ uid, mark, link, … }] in `puts` and [{ uid, mark, forGood }] in `deletes`,
 * and in `both` the titles of notes that were changed on both sides. The link of a put is kept only
 * after it went out, or a change that did not arrive would be taken for an old one.
 */
export function together(notes, known, there, { newUid, now = Date.now() }) {
  const { way, items } = there;
  const list = new Map(notes.map((note) => [note.id, note]));
  const front = [];
  const byUid = new Map(items.map((item) => [item.uid, item]));
  const isSame = known.book === there.book;
  const old = Object.entries(known.links ?? {});
  // In a book that is another one, what is missing was never there, and nothing is deleted.
  const links = new Map(
    isSame
      ? old
      : old.filter(([uid]) => byUid.has(uid)).map(([uid, { gone: _, ...link }]) => [uid, link]),
  );
  const result = { puts: [], deletes: [], both: [] };
  let free = newId(notes);

  const put = (uid, item, note) => {
    const { title, text, hash } = outward(note, way);
    const time = (value) => Math.floor((value ?? now) / 1000);
    result.puts.push({
      ...{ uid, mark: item?.mark ?? null, title, text },
      ...{ changed: time(note.changed), made: time(note.made ?? note.changed) },
      link: { id: note.id, sent: hash, own: hash },
    });
  };
  const send = (note) => {
    const uid = newUid();
    links.set(uid, { id: note.id, sent: '', own: '' });
    put(uid, null, note);
  };
  const agree = (uid, item, note) =>
    links.set(uid, { id: note.id, sent: hashOf(item.text), own: outward(note, way).hash });
  const bring = (item) => {
    links.delete(item.uid);
    const lines = inward(item.text, way);
    const note = {
      ...{ id: free, text: textOf(lines), format: 1 },
      ...{ made: (item.made || item.changed) * 1000 || now, changed: item.changed * 1000 || now },
    };
    if (isEmpty(note)) return;
    free += 1;
    front.push(note);
    agree(item.uid, item, note);
  };

  const missing = [...links].filter(([uid, link]) => link.sent && !byUid.has(uid));
  const isElsewhere =
    missing.length >= MANY && ![...links].some(([uid, link]) => link.sent && byUid.has(uid));

  for (const [uid, link] of [...links]) {
    const item = byUid.get(uid);
    const note = list.get(link.id);
    if (!item) {
      if (isOut(note)) {
        const isNew = !link.sent || isElsewhere || outward(note, way).hash !== link.own;
        if (isNew) {
          put(uid, null, note);
          continue;
        }
        list.set(note.id, { ...note, deleted: now, pinned: false });
      }
      links.delete(uid);
      continue;
    }
    const isNews = hashOf(item.text) !== link.sent;
    if (isOut(note)) {
      const { hash } = outward(note, way);
      const isChanged = hash !== link.own;
      if (hash === hashOf(item.text)) agree(uid, item, note);
      else if (isNews ? isChanged || item.conflict : isChanged && item.more) {
        result.both.push(titleOf(note));
        bring(item);
        send(note);
      } else if (isNews) {
        const next = {
          ...note,
          ...{ text: merged(note, item.text, way), format: 1 },
          changed: item.changed * 1000 || now,
        };
        list.set(note.id, next);
        agree(uid, item, next);
      } else if (isChanged) put(uid, item, note);
      continue;
    }
    // One that somebody is emptying right now is still there.
    if (note && !note.deleted && !note.locked) continue;
    const isWanted = note || link.gone;
    if (isNews || !isWanted) {
      bring(item);
    } else result.deletes.push({ uid, mark: item.mark, forGood: Boolean(note?.locked) });
  }

  const linked = new Set([...links.values()].map(({ id }) => id));
  const plain = (text) => textOf(inward(text, way)).trimEnd();
  const alone = [...list.values()].filter((note) => isOut(note) && !linked.has(note.id));
  const news = items.filter(({ uid }) => !links.has(uid));
  // The same note can be there already, when notes went this way before.
  const twins = news.length ? alone.map((note) => plain(outward(note, way).text)) : [];
  for (const item of news) {
    const twin = twins.indexOf(plain(item.text));
    if (twin >= 0) {
      twins.splice(twin, 1);
      agree(item.uid, item, alone.splice(twin, 1)[0]);
    } else bring(item);
  }
  alone.forEach((note) => send(note));

  return {
    ...result,
    notes: [...front, ...list.values()],
    links: { book: there.book, links: Object.fromEntries(links) },
  };
}
