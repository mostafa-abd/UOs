/** A dialog to choose one file or one folder, for the panes of System Settings. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { call } from '../core/system.js';
import { folderIcon, symbol } from '../art/icons.js';
import { formatBytes } from '../data/home-files.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

const box = { folder: '', entries: [], chosen: '', problem: '' };
let wish = null;

const nameOf = (path) => path.split('/').at(-1);
const fits = ({ name, kind }) =>
  kind === 'folder' || (!wish.folders && (!wish.ends || wish.ends.test(name)));

function draw() {
  const { folder, chosen, problem } = box;
  const rows = box.entries.filter(fits).map((entry) => {
    const path = folder ? `${folder}/${entry.name}` : entry.name;
    const isFolder = entry.kind === 'folder';
    return `<div class="pick-row"><button ${on(isFolder ? 'choose:folder' : 'choose:file', path)} aria-pressed="${path === chosen}">${isFolder ? folderIcon() : symbol('documents')}<span>${esc(entry.name)}</span><small>${isFolder ? '' : formatBytes(entry.bytes)}</small></button></div>`;
  });
  const up = folder.split('/').slice(0, -1).join('/');
  const empty = problem || (wish.folders ? 'No folders in here' : wish.empty) || 'Nothing here';
  openLayer(
    `<div class="dialog file-picker phone-picker glass thick" role="dialog" aria-label="${wish.title}"><header><button ${on('choose:folder', up)} aria-label="Folder above" ${folder ? '' : 'disabled'}>${symbol('back', 2)}</button><h2>${esc(folder ? nameOf(folder) : 'Home')}</h2></header><section>${rows.join('') || `<p class="empty">${esc(empty)}</p>`}</section><div><button ${on('layer:close')}>Cancel</button><button class="primary" ${on('choose:done')} ${wish.any || (wish.folders ? folder : chosen) ? '' : 'disabled'}>${wish.go}</button></div></div>`,
    { dim: true },
  );
}

async function open(folder) {
  Object.assign(box, { folder, chosen: '', problem: '', entries: [] });
  box.entries = await call('files.list', folder).catch(
    ({ message }) => ((box.problem = message), []),
  );
  draw();
}

/**
 * `ends` is a pattern for the names that can be chosen, and `folders` lets a folder be chosen
 * instead. With `any` it can be either. `then` gets the path.
 */
export function choose(options) {
  wish = { go: 'Choose', ...options };
  open(options.start ?? '');
}

export const initChooseFile = () =>
  registerActions({
    'choose:folder': open,
    'choose:file': (path) => {
      box.chosen = box.chosen === path ? '' : path;
      draw();
    },
    'choose:done': () => {
      closeLayer();
      wish.then(wish.folders ? box.folder : box.chosen || (wish.any ? box.folder : ''));
    },
  });
