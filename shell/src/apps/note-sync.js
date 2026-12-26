/**
 * Notes on other devices: takes them through an account that is there already, if the person switched
 * that on in System Settings › Internet Accounts. See data/note-sync.js for how both sides come
 * together, and system/src/online/notes.rs for the way to the server.
 */
import { prefs, onPrefChange, setPref } from '../core/prefs.js';
import { hashOf, together } from '../data/note-sync.js';
import { ask, onOnline } from '../data/online.js';
import { notify } from '../shell/notifications.js';
import { renderWindow, windows } from '../shell/windows.js';
import { saveNow } from './note-editor.js';

/** Nobody waits for each letter, and each version is a new message in a mail account. */
const SOON = 5000;

let isOn = false;
let timer = null;
/** One after the other, or two of them would send the same note. */
let running = Promise.resolve();
/** Texts that the server cannot take. Each one is told once. */
const refused = new Set();

const newUid = () => crypto.randomUUID().toUpperCase();
const linksNow = () => prefs.noteLinks.links ?? {};
const keepLinks = (links) => setPref('noteLinks', { ...prefs.noteLinks, links });

function later() {
  clearTimeout(timer);
  timer = setTimeout(run, SOON);
}

const run = () => (running = running.then(meet).catch(() => {}));

async function meet() {
  clearTimeout(timer);
  const there = await ask('notes');
  isOn = Boolean(there);
  // Before everything was brought once, a note that is missing means nothing.
  if (!there?.whole) return;
  saveNow();
  const done = together(prefs.notes, prefs.noteLinks, there, { newUid });
  const isOther =
    done.notes.length !== prefs.notes.length ||
    done.notes.some((note, at) => note !== prefs.notes[at]);
  // The links first: if only they arrive, a note comes back, and none is deleted.
  if (JSON.stringify(done.links) !== JSON.stringify(prefs.noteLinks))
    setPref('noteLinks', done.links);
  if (isOther) {
    setPref('notes', done.notes);
    if (windows.has('notes')) renderWindow('notes');
  }
  for (const title of done.both)
    notify(
      'notes',
      `“${title}” was changed in two places`,
      'Both versions were kept. Delete the one that you do not need.',
    );
  const { account } = there;
  for (const { link, ...put } of done.puts) {
    const isSent = await ask('put-note', { account, ...put }).then(
      () => true,
      ({ message }) => failed(put, message),
    );
    // It can have changed again meanwhile, and then the next time sends it.
    if (isSent && linksNow()[put.uid]) keepLinks({ ...linksNow(), [put.uid]: link });
  }
  for (const one of done.deletes) {
    const isGone = await ask('delete-note', { account, ...one }).then(
      () => true,
      ({ message }) => failed(one, message),
    );
    if (!isGone) continue;
    keepLinks(Object.fromEntries(Object.entries(linksNow()).filter(([uid]) => uid !== one.uid)));
  }
}

function failed({ title, text = '' }, message) {
  // The program has something newer, and says so with this word. Then it is all compared again.
  if (message === 'changed') later();
  else if (title && !refused.has(hashOf(text))) {
    refused.add(hashOf(text));
    notify('notes', `“${title}” was not sent`, message);
  }
  return false;
}

/** A note that goes for ever, without a time in Recently Deleted. It must not come back. */
export function goneForEver(notes) {
  const ids = new Set(notes.map(({ id }) => id));
  const links = Object.entries(linksNow());
  if (!links.some(([, { id }]) => ids.has(id))) return;
  keepLinks(
    Object.fromEntries(
      links.map(([uid, link]) => [uid, ids.has(link.id) ? { ...link, gone: true } : link]),
    ),
  );
}

export function initNoteSync() {
  onOnline(({ changed }) => changed === 'notes' && run());
  onPrefChange((key) => isOn && key === 'notes' && later());
  run();
}
