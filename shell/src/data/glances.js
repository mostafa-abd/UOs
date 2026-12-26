/**
 * What the computer reads for Quick Look: pages of PDF files, words of documents, the names in an
 * archive, and fonts. It is kept only while Quick Look shows something.
 */
import { call, system } from '../core/system.js';
import { isArchive } from './archives.js';
import { endOf, fileUrl } from './home-files.js';

const ends = (text) => new Set(text.split(' '));
const DOCUMENTS = ends(
  'DOCX DOCM XLSX XLSM PPTX PPTM ODT ODS ODP OTT EPUB RTF HTML HTM XHTML FB2 EML VCF ICS SRT VTT',
);
const FONTS = ends('TTF OTF WOFF WOFF2');
/** To see what is in one of these, all of it has to be read. */
const WHOLE = /\.(tar|tgz|tbz2?|txz|tzst|gz|bz2|xz|zst)(\.\w+)?$/i;
const LARGEST_WHOLE = 200e6;

/** Which of these ways fits a file, or null. */
export function glanceOf(item) {
  if (!system || !item.path || item.kind === 'folder' || item.kind === 'text') return null;
  const end = endOf(item.name);
  if (end === 'PDF') return 'pages';
  if (DOCUMENTS.has(end)) return 'words';
  if (FONTS.has(end)) return 'font';
  if (isArchive(item.name) && !(WHOLE.test(item.name) && item.bytes > LARGEST_WHOLE))
    return 'inside';
  return null;
}

/** Answers by file and date: { … }, { problem }, or a promise that is still on its way. */
const known = new Map();
let fonts = [];
/** The numbers of these jobs never meet those of the windows of archives. */
let job = 1e9;
const running = new Set();

const keyOf = (item) => `${item.path}|${Number(item.modified)}`;
/** Pages of a file in a folder with a password come themselves, because they are kept nowhere. */
const pictureOf = (path) => (path.startsWith('data:') ? path : fileUrl(path));

async function inside(path) {
  const own = ++job;
  running.add(own);
  try {
    const about = await call('archives.open', { path, password: null, languages: [], job: own });
    if (!about.id) return { problem: 'The names in this archive require a password.' };
    const items = await call('archives.list', about.id, '');
    call('archives.close', about.id).catch(() => {});
    return { ...about, items };
  } finally {
    running.delete(own);
  }
}

async function font(path) {
  const face = new FontFace(
    `look-${++job}`,
    Uint8Array.from(atob(await call('files.font', path)), (letter) => letter.charCodeAt(0)),
  );
  await face.load();
  document.fonts.add(face);
  fonts.push(face);
  return { family: face.family };
}

const ways = {
  pages: async (path) => {
    const { pages, shape, picture } = await call('files.page', path, 1);
    return { pages, shape, pictures: new Map([[1, pictureOf(picture)]]) };
  },
  words: (path) => call('files.words', path),
  font,
  inside,
};

/** What is known of a file, or null while it is read. `then` hears when that has changed. */
export function glance(item, then) {
  const way = glanceOf(item);
  if (!way) return {};
  const key = keyOf(item);
  if (!known.has(key)) {
    known.set(key, null);
    ways[way](item.path)
      .catch(({ message }) => ({ problem: message }))
      .then((answer) => {
        if (!known.has(key)) return;
        known.set(key, answer);
        then();
      });
  }
  return known.get(key);
}

/** The address of one page, or null when it cannot be drawn. */
export async function askPage(item, number) {
  const about = known.get(keyOf(item));
  if (!about?.pictures) return null;
  if (!about.pictures.has(number)) {
    const answer = await call('files.page', item.path, number).catch(() => null);
    about.pictures.set(number, answer && pictureOf(answer.picture));
  }
  return about.pictures.get(number);
}

/** Forgets everything, and stops what is still being read. */
export function endGlances() {
  known.clear();
  running.forEach((own) => call('archives.stop', own).catch(() => {}));
  fonts.forEach((face) => document.fonts.delete(face));
  fonts = [];
}
