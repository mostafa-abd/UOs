/**
 * What the shell works out about moves and copies: how fast they go, and which names it still has
 * to ask about. system/src/transfer.rs does the work. The samples only change their lists.
 */
import {
  copyItem,
  duplicateItem,
  findItem,
  folders,
  holderOf,
  isProtected,
  moveItem,
  pathOf,
  refOf,
  trashItem,
} from './folders.js';
import { leftText } from './archives.js';
import { formatBytes } from './home-files.js';

/** The speed changes all the time, so what was a moment ago counts for less and less. */
const MEMORY = 0.85;

/** Counts along with a job. `now` is in seconds. Each call answers with what the panel shows. */
export function makeGauge(total) {
  let last = null;
  let speed = 0;
  return ({ bytes, rests }, now) => {
    if (rests) {
      last = null;
      return { line: 'Paused' };
    }
    const seconds = last ? now - last.now : 0;
    if (last && seconds > 0.05) {
      const latest = (bytes - last.bytes) / seconds;
      speed = speed ? speed * MEMORY + latest * (1 - MEMORY) : latest;
    }
    if (!last || seconds > 0.05) last = { bytes, now };
    const done = Math.min(bytes, total);
    const left = speed && done > total / 50 ? ` · ${leftText((total - done) / speed)}` : '';
    // The last part waits until the disk has everything.
    if (total && done >= total) return { percent: 100, line: 'Finishing…' };
    return {
      percent: total ? (done / total) * 100 : 0,
      line: total ? `${formatBytes(done)} of ${formatBytes(total)}${left}` : '',
    };
  };
}

/**
 * Goes through the names that are taken. `ask(clash, more)` answers with { choice, all }, or with
 * null when everything ends. `more` is how many of the same sort come after this one. Folders
 * inside of folders that become one also become one. Answers with what `files.transfer` takes.
 */
export async function chooseAll(clashes, ask) {
  const choices = {};
  const forAll = {};
  const isInside = ({ key }) => {
    const above = key.slice(0, key.lastIndexOf('/'));
    return !key.includes('/') || choices[above] === 'merge';
  };
  for (const [at, clash] of clashes.entries()) {
    if (!isInside(clash)) continue;
    const { key, folders: both, fixed } = clash;
    if (both && key.includes('/')) {
      choices[key] = 'merge';
      continue;
    }
    const sort = both ? 'folders' : 'files';
    if (forAll[sort] && !(fixed && forAll[sort] === 'replace')) {
      choices[key] = forAll[sort];
      continue;
    }
    // What is in folders only counts when it is sure that somebody has to be asked about it.
    const more = clashes
      .slice(at + 1)
      .filter((one) => one.folders === both && isInside(one)).length;
    const answer = await ask(clash, more);
    if (!answer) return null;
    choices[key] = answer.choice;
    if (answer.all) forAll[sort] = answer.choice;
  }
  // For what nobody was asked about, because it came later or there was too much of it.
  return { '*/': 'merge', '*': forAll.files ?? 'both', ...choices };
}

/* ---------- Samples ---------- */

const sameName = (place, name) => folders[place].items.find((item) => item.name === name);

/** The same answer as that of `files.plan`. */
export function planSamples(kind, refs, to) {
  const clashes = [];
  const look = (ref, place, key) => {
    const [from, there] = [findItem(ref), sameName(place, findItem(ref).name)];
    if (!there || holderOf(ref) === place) return;
    const both = [from, there].every((item) => item.kind === 'folder' && !item.alias);
    clashes.push({ key, folders: both, fixed: isProtected(there), from, to: there });
    if (!both) return;
    for (const item of folders[from.target].items)
      look(refOf(from.target, item), there.target, `${key}/${item.name}`);
  };
  if (kind !== 'duplicate') for (const ref of refs) look(ref, to, findItem(ref).name);
  return { bytes: 0, clashes, trash: true };
}

/** Moves or copies samples as the user wants it. */
export function carrySamples(kind, refs, to, choices, batch) {
  const works = {
    move: moveItem,
    copy: copyItem,
    duplicate: (ref, _, into) => duplicateItem(ref, into),
  };
  const work = works[kind];
  const carry = (ref, place, key) => {
    const item = findItem(ref);
    const there = holderOf(ref) === place ? null : sameName(place, item.name);
    const choice = there ? (choices[key] ?? choices['*']) : 'new';
    if (choice === 'skip') return;
    if (choice === 'merge') {
      for (const one of [...folders[item.target].items])
        carry(refOf(item.target, one), there.target, `${key}/${one.name}`);
      if (kind === 'move' && !folders[item.target].items.length) {
        batch.steps.push({ kind: 'removed', path: pathOf(ref) });
        const holder = folders[holderOf(ref)];
        holder.items = holder.items.filter((one) => one !== item);
      }
      return;
    }
    if (choice === 'replace') trashItem(refOf(place, there), batch);
    work(ref, place, batch);
  };
  for (const ref of refs) if (findItem(ref)) carry(ref, to, findItem(ref).name);
  return { problems: [], stopped: false };
}
