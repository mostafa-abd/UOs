/**
 * The parts of Get Info that the computer has to look up: the real size of folders, comments, what
 * a picture or a film says about itself, who may use a file, and checksums.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { call, onSystem, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import {
  canStart,
  compareSum,
  contentText,
  exactSize,
  kindsText,
  levelOf,
  mediaRows,
  modeOf,
} from '../data/facts.js';
import { diskOf, findItem, giveMark, hideItem, holderOf, placeOf, wayTo } from '../data/folders.js';
import { fileUrl, formatBytes } from '../data/home-files.js';
import { notify } from '../shell/notifications.js';
import { ask } from './file-ask.js';
import { foldout, isOpen, onUnfold } from './foldout.js';

const SUMS = 'Checksums';
const nobody = { key: '', refs: [], about: null, size: null, media: null, sums: null };

let shown = { ...nobody };
let draw = () => {};
/** Does a change that can be undone, see files.js. */
let change = async () => {};

export const row = (name, value) => `<div><dt>${name}:</dt><dd>${value}</dd></div>`;

/** Ends what still runs for an item that nobody looks at any more. */
export function forgetFacts() {
  for (const job of [shown.job, shown.sumJob]) if (job) call('files.stop', job).catch(() => {});
  shown = { ...nobody };
}

const isFile = (item) => !['folder', 'app', 'launcher'].includes(item.kind);

/** Looks up everything about the items once, and again when they changed. */
function look(refs) {
  const items = refs.map(findItem);
  if (!system || items.some((item) => !item?.path || item.gone)) return shown;
  const key = items.map(({ path, mark }) => `${path}\n${mark}`).join('\n');
  if (key === shown.key) return shown;
  const before = shown.path === items[0].path ? shown : null;
  forgetFacts();
  const mine = { ...nobody, key, refs, path: items[0].path, about: before?.about ?? null };
  shown = mine;
  const take = (name) => (value) => {
    if (shown !== mine) return;
    mine[name] = value;
    draw();
  };
  if (items.length > 1 || items[0].kind === 'folder') {
    mine.job = Date.now();
    const paths = items.map(({ path }) => path);
    call('files.measure', mine.job, paths)
      .catch(() => null)
      .then(take('size'));
  }
  if (items.length > 1) return mine;
  const [item] = items;
  call('files.properties', item.path)
    .catch(() => null)
    .then(take('about'));
  if (item.kind === 'picture') lookAtPicture(item, take('media'));
  else if (['audio', 'video'].includes(item.kind))
    call('files.media', item.path)
      .catch(() => null)
      .then(take('media'));
  if (isFile(item) && isOpen(SUMS, false)) addUp();
  return mine;
}

/** The page knows how large a picture is as soon as it can show it. */
async function lookAtPicture({ path }, take) {
  const image = new Image();
  image.src = fileUrl(path);
  const [size, notes] = await Promise.all([
    image.decode().then(
      () => ({ width: image.naturalWidth, height: image.naturalHeight }),
      () => ({}),
    ),
    call('files.media', path).catch(() => null),
  ]);
  take({ ...size, ...notes });
}

async function addUp() {
  const mine = shown;
  if (mine.sums || mine.sumJob) return;
  mine.sumJob = Date.now() + 1;
  mine.sums = await call('files.sums', mine.sumJob, mine.path).catch(({ message }) => ({
    problem: message,
  }));
  if (shown === mine) draw();
}

/* ---------- What the window shows ---------- */

/** The size of one item, with everything in it. */
export function sizeText(refs) {
  const { size, key } = look(refs);
  const items = refs.map(findItem);
  if (items.length === 1 && isFile(items[0]))
    return items[0].bytes === undefined ? (items[0].size ?? '--') : exactSize(items[0].bytes);
  if (!key) return null;
  if (!size) return 'Counting…';
  const text = `${size.done ? exactSize(size.bytes) : `${formatBytes(size.bytes)}…`}<br>${contentText(size, items.filter(({ kind }) => kind === 'folder').length)}`;
  return size.done ? `${text}<br>${formatBytes(size.taken)} on the disk` : text;
}

const tick = (label, action, isOn, disabled = false, title = '') =>
  `<label class="tick" ${title ? `title="${title}"` : ''}><input type="checkbox" ${on(action)} ${isOn ? 'checked' : ''} ${disabled ? 'disabled' : ''}> ${label}</label>`;

/** More rows of the first part. */
export function generalRows(ref) {
  const { about } = look([ref]);
  const item = findItem(ref);
  if (!about) return '';
  const canChange = about.mine && placeOf(ref) !== 'trash' && !diskOf(holderOf(ref))?.readOnly;
  const boxes = [
    tick(
      'Read only',
      'info:read-only',
      about.readOnly,
      !canChange,
      'It cannot be changed, renamed, moved or deleted until this is off',
    ),
    // The menu View brings hidden files back.
    'filesHidden' in prefs
      ? tick('Hidden', 'info:hidden', item.name.startsWith('.'), !canChange || about.readOnly)
      : '',
  ];
  return `${row('Path', `<span class="path">${esc(about.path)}</span> <button class="copy" ${on('files:copy-path', ref)} aria-label="Copy the path" title="Copy the path">${symbol('copy', 2)}</button>`)}<div class="ticks">${boxes.join('')}</div>`;
}

const link = (address) => {
  const isPage = /^https?:\/\//.test(address);
  return isPage
    ? `<button class="address" ${on('info:page', address)}>${esc(address)}</button>`
    : esc(address);
};

function morePart(ref) {
  const { media, about } = look([ref]);
  const rows = mediaRows(media ?? {}).map(([name, value]) => row(name, esc(value)));
  if (about?.from) rows.push(row('From', link(about.from)));
  if (about?.page && about.page !== about.from) rows.push(row('Page', link(about.page)));
  return rows.length ? foldout('More', `<dl>${rows.join('')}</dl>`) : '';
}

const levels = { change: 'Can change it', look: 'Can only look', none: 'Has no access' };

function rightsPart(ref) {
  const { about } = look([ref]);
  if (!about) return '';
  const { mode, owner, group, mine, folder, readOnly } = about;
  const item = findItem(ref);
  const isFixed = !mine || readOnly || placeOf(ref) === 'trash' || diskOf(holderOf(ref))?.readOnly;
  const choice = (name, title, place) => {
    const now = levelOf(mode, place);
    const options = Object.entries(levels)
      .filter(([level]) => level !== 'none' || name !== 'owner')
      .map(
        ([level, label]) =>
          `<option value="${level}" ${level === now ? 'selected' : ''}>${label}</option>`,
      );
    return `<label class="right"><span>${title}</span><span class="select"><select data-right="${name}" ${isFixed ? 'disabled' : ''}>${options.join('')}</select>${symbol('select', 2.2)}</span></label>`;
  };
  const why = !mine
    ? '<p>Only the owner can change this.</p>'
    : readOnly
      ? '<p>This item is read only at the moment.</p>'
      : '';
  const start =
    !folder && ['file', 'text'].includes(item.kind)
      ? tick('May be started as a program', 'info:start', canStart(mode), isFixed)
      : '';
  const inside =
    folder && !isFixed
      ? `<button class="text-button" ${on('info:spread')}>Apply to Everything in It…</button>`
      : '';
  return foldout(
    'Sharing and rights',
    `<div class="rights">${choice('owner', `${esc(owner)}${mine ? ' (you)' : ''}`, 2)}${choice('group', `Group “${esc(group)}”`, 1)}${choice('others', 'Everyone else', 0)}${start}${why}${inside}</div>`,
    false,
  );
}

function commentPart(ref) {
  const { about } = look([ref]);
  if (!about) return '';
  const { path } = findItem(ref);
  return foldout(
    'Comment',
    `<div class="comment" data-key="${esc(path)}"><textarea data-comment rows="2" maxlength="1000" dir="auto" aria-label="Comment" placeholder="Write something about it" ${about.mine ? '' : 'disabled'}>${esc(about.comment ?? '')}</textarea></div>`,
  );
}

function sumsPart(ref) {
  const { key, sums, percent, compare = '' } = look([ref]);
  if (!key || !isFile(findItem(ref))) return '';
  if (!sums)
    return foldout(
      SUMS,
      `<p>${percent ? `Reading… ${Math.round(percent)}%` : 'Reading…'}</p>`,
      false,
    );
  if (sums.problem) return foldout(SUMS, `<p>${esc(sums.problem)}</p>`, false);
  const names = { md5: 'MD5', sha1: 'SHA-1', sha256: 'SHA-256' };
  const rows = Object.entries(names)
    .filter(([id]) => sums[id])
    .map(([id, name]) => row(name, `<code>${sums[id]}</code>`));
  const same = compareSum(compare, sums);
  const verdict =
    same === null
      ? ''
      : same
        ? '<p class="good">It is the same. The file arrived as it should.</p>'
        : '<p class="problem">It is not the same as any of these.</p>';
  return foldout(
    SUMS,
    `<dl>${rows.join('')}</dl><input class="compare" data-compare value="${esc(compare)}" placeholder="Paste a checksum to compare" aria-label="A checksum to compare" autocomplete="off" spellcheck="false">${verdict}`,
    false,
  );
}

/** All further parts about one item. */
export const factParts = (ref) =>
  system && findItem(ref)?.path
    ? morePart(ref) + commentPart(ref) + rightsPart(ref) + sumsPart(ref)
    : '';

/** Get Info for several items at once. */
export function manyBody(refs) {
  const items = refs.map(findItem);
  const places = new Set(refs.map((ref) => holderOf(ref) ?? 'home'));
  const where = places.size === 1 ? esc(wayTo([...places][0])) : 'Different folders';
  const size = sizeText(refs) ?? '--';
  return `<header><b class="count">${refs.length}</b><div><b>${refs.length} items</b><small>${kindsText(items)}</small></div></header>${foldout('General', `<dl>${row('Size', size)}${row('Where', where)}</dl>`)}`;
}

/* ---------- Changes ---------- */

/** Looks again at what no list says, such as the rights. */
export async function refreshFacts() {
  if (!shown.path || shown.refs.length > 1) return;
  const mine = shown;
  const about = await call('files.properties', mine.path).catch(() => null);
  if (shown !== mine) return;
  mine.about = about;
  draw();
}

/** Changes something about the item in the window. `what` is the name of its call. */
async function set(what, value, before, name) {
  const [ref] = shown.refs;
  await change((batch) => giveMark(ref, what, value, batch, before), findItem(ref)?.name, name);
  await refreshFacts();
}

function setRights(more) {
  const { mode, folder } = shown.about;
  const now = {
    owner: levelOf(mode, 2),
    group: levelOf(mode, 1),
    others: levelOf(mode, 0),
    start: canStart(mode),
    folder,
  };
  return set(
    'rights',
    modeOf({ ...now, ...more }),
    mode.toString(8).padStart(3, '0'),
    'Change of Rights',
  );
}

async function spread() {
  const { path } = shown;
  const name = findItem(shown.refs[0]).name;
  const sure = await ask(
    `Give everything in “${name}” the same rights?`,
    'Every file and folder in it gets the rights that you see here. This cannot be undone.',
    [
      ['', 'Cancel'],
      ['yes', 'Apply'],
    ],
  );
  if (!sure) return;
  try {
    const { failed } = await call('files.spreadRights', path);
    if (failed) notify('files', name, `${failed} items kept their rights.`);
  } catch ({ message }) {
    notify('files', name, message);
  }
}

export function initFacts({ redraw, change: work }) {
  draw = redraw;
  change = work;
  onUnfold(SUMS, () => addUp().then(draw));
  registerActions({
    'info:read-only': () => {
      const isOn = shown.about.readOnly;
      return set('readOnly', isOn ? '' : 'on', isOn ? 'on' : '', 'Read Only');
    },
    'info:hidden': async () => {
      const [ref] = shown.refs;
      const { name } = findItem(ref);
      await change((batch) => hideItem(ref, batch), name, 'Hide');
      if (!name.startsWith('.') && !prefs.filesHidden)
        notify('files', name, 'It is hidden now. The menu View shows hidden files.');
    },
    'info:start': () => setRights({ start: !canStart(shown.about.mode) }),
    'info:spread': spread,
    'info:page': (address) =>
      call('web.open', address).catch(({ message }) => notify('files', 'Page', message)),
  });
  document.addEventListener('change', ({ target }) => {
    const { right } = target.dataset ?? {};
    if (right) return setRights({ [right]: target.value });
    if (target.matches?.('[data-comment]'))
      return set('comment', target.value.trim(), shown.about.comment ?? '', 'Comment');
  });
  document.addEventListener('input', ({ target }) => {
    if (!target.matches?.('[data-compare]')) return;
    shown.compare = target.value;
    draw();
  });
  if (!system) return;
  onSystem('measured', ({ job, percent, ...size }) => {
    if (job === shown.sumJob) shown.percent = percent;
    else if (job === shown.job && !shown.size?.done) shown.size = size;
    else return;
    if ($('[data-window="info"]')) draw();
    else forgetFacts();
  });
}
