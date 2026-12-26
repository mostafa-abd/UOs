/**
 * Tells about updates at the right moment: one that waits for an answer, one that waits for a
 * restart, what is new after it, and one that was taken back. Each is said once.
 */
import { runAction } from '../core/actions.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, installed, screenIsLocked } from '../core/system.js';
import { describeFound } from '../data/updates.js';
import { notify } from './notifications.js';

const MINUTE = 60 * 1000;
/** The update service looks every six hours. This only reads what it wrote down. */
const PAUSE = 30 * MINUTE;

const nameOf = (version) => `Universal OS ${version.split('+')[0]}`;

/**
 * What to say now, or null: { key, title, text, actions }. `said` has the key of each kind that was
 * said last.
 */
export function newsOf(state, said = {}) {
  if (!state || state.running) return null;
  const isNew = (kind, key) => String(said[kind] ?? '') !== String(key);
  const last = state.history?.at(-1);
  const { undone, found } = state;
  if (undone && isNew('undone', undone.time))
    return {
      kind: 'undone',
      key: undone.time,
      title: 'The last update was undone',
      text: `${undone.text}. Your files and settings were not changed.`,
      actions: [['open', 'Details…']],
    };
  if (state.restart) {
    if (last?.what !== 'update' || !isNew('restart', last.time)) return null;
    return {
      kind: 'restart',
      key: last.time,
      title: 'An update is ready',
      text: 'It will be used after a restart. Until then, you can continue working.',
      actions: [
        ['restart', 'Restart…'],
        ['news', 'What Is New'],
      ],
    };
  }
  // An update only of other parts has no list that anybody wants to read.
  if (last?.what === 'update' && last.version !== last.from && isNew('version', last.version))
    return {
      kind: 'version',
      key: last.version,
      title: `This is ${nameOf(last.version)}`,
      text: 'The update is complete. See what is new.',
      actions: [['news', 'What Is New']],
    };
  if (found && !state.automatic && !state.waits && !state.old) {
    // At most once a day for the same one.
    const key = `${found.version ?? found.count} ${Math.floor(state.checked / 86400)}`;
    if (!isNew('found', key)) return null;
    return {
      kind: 'found',
      key,
      title: 'An update is ready',
      text: `${describeFound(found)}. You can continue working while it is installed.`,
      actions: [
        ['now', 'Update Now'],
        ['night', 'Tonight'],
        ['later', 'Later'],
      ],
    };
  }
  return null;
}

const openPane = () => runAction('settings:open', 'updates');
const acts = {
  restart: () => runAction('power:ask-restart'),
  news: () => runAction('updates:news'),
  now: () => call('updates.start').then(openPane),
  night: () => call('updates.wait', 'night'),
  later: () => call('updates.wait', 'later'),
};

async function look() {
  if (!screenIsLocked()) {
    const news = newsOf(await call('updates.state').catch(() => null), prefs.updateNews);
    if (news) {
      setPref('updateNews', { ...prefs.updateNews, [news.kind]: news.key });
      notify('settings', news.title, news.text, {
        actions: news.actions,
        act: (name) =>
          Promise.resolve((acts[name] ?? openPane)()).catch(({ message }) =>
            notify('settings', 'This did not work', message),
          ),
      });
    }
  }
  setTimeout(look, PAUSE);
}

export function initUpdateNews() {
  // The desktop comes first.
  if (installed) setTimeout(look, 20000);
}
