/** Aliases of files, and apps that lie on the desktop or in a folder: their menu and their opening. */
import { registerActions, runAction } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { automationOf } from '../data/automation-apps.js';
import { appName, plainName } from '../data/apps.js';
import {
  findByPath,
  findItem,
  holderOf,
  makeAlias,
  makeLauncher,
  pathOf,
  placeOf,
  titleOf,
} from '../data/folders.js';
import { systemApps } from '../data/system-apps.js';
import { announceFiles, followFile, isFileInDock, pinItem } from '../shell/dock.js';
import { item as menuItem, line } from '../shell/menu.js';
import { notify } from '../shell/notifications.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

export { announceFiles, followFile };

const isHere = (app) =>
  Boolean(systemApps[app] || automationOf(app)) || prefs.installed.includes(app);

function askGone(ref, name) {
  openLayer(
    `<div class="dialog glass thick" role="alertdialog" aria-label="The original no longer exists"><h2>“${esc(name)}” cannot be opened</h2><p>The original was deleted, renamed or moved, or it is on a disk that is not connected.</p><div><button ${on('files:trash-alias', ref)}>Move to Trash</button><button class="primary" ${on('layer:close')}>OK</button></div></div>`,
    { dim: true },
  );
}

/**
 * Opens an app that lies in a folder, or says why an alias leads nowhere. Returns false when the
 * item can be opened like any other. Nothing in the file is ever run: it only names an app, and
 * that app has to be installed.
 */
export function openStandIn(ref) {
  const item = findItem(ref);
  if (item.kind === 'launcher') {
    if (isHere(item.target)) runAction('dock:open', item.target);
    else if (item.target.startsWith('automation-'))
      notify('files', item.name, 'This automation was deleted.');
    else notify('files', item.name, 'This app is not installed on this computer.');
    return true;
  }
  if (!item.alias) return false;
  if (item.gone) askGone(ref, titleOf(item));
  else if (item.kind === 'folder' && !item.target)
    notify('files', item.name, 'The original is outside your folders.');
  else if (item.link && item.kind !== 'folder') runAction('files:open-path', item.original);
  else return false;
  return true;
}

/** The rows of the file menu that are about aliases and the dock. */
export function aliasItems(ref, refs, { isFixed }) {
  const item = findItem(ref);
  const one = refs.length === 1;
  const isApp = item.kind === 'app';
  const isStandIn = item.alias || item.kind === 'launcher';
  const canShow = item.kind === 'launcher' ? isHere(item.target) : item.original != null;
  const inDock = !one
    ? ''
    : isApp || item.kind === 'launcher'
      ? pinItem(item.target)
      : menuItem(
          isFileInDock(pathOf(ref)) ? 'Remove from Dock' : 'Keep in Dock',
          'dock:keep-file',
          ref,
        );
  return (
    line +
    (one && isStandIn
      ? menuItem('Show Original', 'files:original', ref, { keys: '⌘R', disabled: !canShow })
      : '') +
    (isApp ? '' : menuItem('Make Alias', 'files:alias', ref, { keys: '⌃⌘A', disabled: isFixed })) +
    (placeOf(ref) === 'desktop' ? '' : menuItem('Add to Desktop', 'files:to-desktop', ref)) +
    inDock
  );
}

/**
 * `targets(ref)` is everything that a menu acts on, `changeAll(refs, work)` and `change(work)` do
 * the changes and return what is new, and `reveal(ref)` shows a file in its folder.
 */
export function initAliases({ targets, change, changeAll, reveal, place }) {
  const addApp = async (id, to, point) => {
    const make = (batch) => makeLauncher(id, plainName(id), to, batch);
    const ref = await change(make, appName(id), 'Alias');
    if (ref && to === 'desktop' && point) place([ref], point);
    return ref;
  };

  async function showOriginal(ref) {
    const { kind, target, original, name } = findItem(ref) ?? {};
    const automation = kind === 'launcher' && automationOf(target);
    if (automation) return runAction('automations:open', automation.id);
    if (kind === 'launcher') return reveal(`applications/${target}`);
    const found = original != null && (await findByPath(original));
    if (found) reveal(found);
    else if (original === '') runAction('files:go', 'home');
    else notify('files', name, 'The original no longer exists.');
  }

  registerActions({
    'files:alias': (ref) =>
      changeAll(targets(ref), (one, batch) => makeAlias(one, holderOf(one), batch), '', 'Alias'),
    'files:to-desktop': (ref) =>
      changeAll(targets(ref), (one, batch) => makeAlias(one, 'desktop', batch), '', 'Alias'),
    'files:original': showOriginal,
    'files:trash-alias': (ref) => (closeLayer(), runAction('files:trash', ref)),
    'files:add-app': (id) => (closeLayer(), addApp(id, 'desktop')),
  });
  return { addApp };
}
