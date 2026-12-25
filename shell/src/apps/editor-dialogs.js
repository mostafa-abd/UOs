/** Questions of the Text Editor and Drawing, and the panel that finds a file or a place for one. */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { patch } from '../core/patch.js';
import { iconFor } from '../data/apps.js';
import { formatBytes } from '../data/home-files.js';
import {
  folderAbove,
  folderName,
  listFolder,
  pathIn,
  picturesFolder,
  startFolders,
} from '../data/text-files.js';
import { withEnd } from '../core/text.js';
import { withPictureEnd } from '../data/picture-files.js';
import { folderIcon, symbol } from '../art/icons.js';
import { closeLayer, openLayer } from '../shell/overlays.js';

let answer = () => {};
/** Gives the focus back to the text after every dialog. */
let goBack = () => {};

/** Shows a dialog and waits for the answer. It is null when the dialog closes in another way. */
function show(html) {
  openLayer(html, { dim: true });
  const dialog = $('#layer .dialog');
  return new Promise((resolve) => {
    const watcher = new MutationObserver(() => dialog.isConnected || done(null));
    const done = (value) => {
      watcher.disconnect();
      resolve(value);
      setTimeout(goBack);
    };
    watcher.observe($('#layer'), { childList: true });
    answer = (value) => {
      if (!dialog.isConnected) return;
      done(value);
      closeLayer();
    };
  });
}

/** `buttons` holds [answer, label] pairs. The last one is the suggested one. */
export function askUser(title, text, buttons, app = 'editor') {
  const last = buttons.length - 1;
  const row = buttons.map(
    ([value, label], i) =>
      `<button ${i === last ? 'class="primary"' : ''} ${on('editor:answer', value)}>${label}</button>`,
  );
  const answered = show(
    `<div class="dialog editor-dialog glass thick" role="alertdialog" aria-label="${esc(title)}">${iconFor(app)}<h2 dir="auto">${esc(title)}</h2><p>${esc(text)}</p><div>${row.join('')}</div></div>`,
  );
  $('#layer .primary').focus();
  return answered;
}

/* ---------- The panel for files ---------- */

let panel = null;

const row = ({ name, path, kind, bytes, isPicture }) => {
  const isFolder = kind === 'folder';
  const action = isFolder ? 'editor:folder' : 'editor:pick';
  // To save, every file counts, because its name is taken. To open, only text does.
  const fits = panel.pictures ? isPicture : kind !== 'other';
  const disabled = !isFolder && !fits && !panel.saves && !panel.takesAll;
  return `<button type="button" ${on(action, path)} ${disabled ? 'disabled' : ''}>${isFolder ? folderIcon() : symbol(isPicture ? 'pictures' : 'documents')}<span dir="auto">${esc(name)}</span><small>${isFolder || bytes == null ? '' : formatBytes(bytes)}</small></button>`;
};

function draw() {
  const dialog = $('.file-panel');
  if (!dialog) return;
  const { folder, items, problem, saves, replaces } = panel;
  const above = folderAbove(folder);
  const starts = [...(panel.pictures ? [picturesFolder()] : []), ...startFolders()];
  const place = (one) =>
    `<button type="button" ${on('editor:folder', one.path)} aria-pressed="${one.path === folder}">${symbol(one.icon)}<span>${esc(one.name)}</span></button>`;
  patch(
    $('header', dialog),
    `<button type="button" ${on('editor:folder', above ?? '')} aria-label="Folder above" ${above == null ? 'disabled' : ''}>${symbol('back', 2)}</button><h2 dir="auto">${esc(folderName(folder) ?? '')}</h2><nav>${starts.map(place).join('')}</nav>`,
  );
  const list =
    items?.map(row).join('') || `<p class="empty">${items ? 'Nothing here' : 'Opening…'}</p>`;
  patch($('section', dialog), list);
  $('[role="alert"]', dialog).textContent = problem;
  if (saves) $('.primary', dialog).textContent = replaces ? 'Replace' : 'Save';
}

async function openFolder(folder) {
  const mine = panel;
  Object.assign(mine, { folder, items: null, problem: '', replaces: '' });
  draw();
  const news = await listFolder(folder).then(
    (items) => ({ items }),
    ({ message }) => ({ items: [], problem: message }),
  );
  if (panel !== mine || mine.folder !== folder) return;
  Object.assign(mine, news);
  draw();
  $('section', $('.file-panel'))?.scrollTo(0, 0);
}

function openPanel(folder, saves, title, content, buttons, pictures = false) {
  panel = { folder, saves, pictures, items: null, problem: '', replaces: '' };
  const answered = show(
    `<form class="dialog file-picker file-panel glass thick" data-form="editor-panel" role="dialog" aria-label="${title}" novalidate>${content}<header></header><section></section><p class="problem" role="alert"></p><div>${buttons}</div></form>`,
  );
  openFolder(folder);
  return answered;
}

const cancel = `<button type="button" ${on('layer:close')}>Cancel</button>`;

/** Answers with the path of a file, or null. `pictures` offers those instead of text. */
export const chooseFile = (folder, { pictures = false } = {}) =>
  openPanel(folder, false, 'Open', '', cancel, pictures);

/** Answers with the path of any file or folder, or null. The home folder is ''. */
export function chooseAnything(folder) {
  const buttons = `${cancel}<button type="button" class="primary" ${on('editor:this-folder')}>Choose This Folder</button>`;
  const answered = openPanel(folder, false, 'Choose a file or folder', '', buttons);
  panel.takesAll = true;
  return answered;
}

/**
 * Answers with { folder, name, replaces }, or null. `replaces` says that the file is there. A picture
 * can only have one of the ends that Drawing writes.
 */
export function chooseTarget(folder, name, { pictures = false } = {}) {
  const answered = openPanel(
    folder,
    true,
    'Save',
    `<label>Save As:<input name="name" value="${esc(name)}" dir="auto" autocomplete="off" spellcheck="false" maxlength="200"></label>`,
    `${cancel}<button class="primary">Save</button>`,
    pictures,
  );
  const field = $('.file-panel [name="name"]');
  field.focus();
  // The end of the name stays when the user types another one.
  field.setSelectionRange(0, name.replace(/\.[^.]+$/, '').length);
  return answered;
}

/** Return in the panel, or its button. */
export function submitPanel(form) {
  if (!panel?.saves || !panel.items) return;
  const { folder, items } = panel;
  const typed = form.elements.name.value.trim();
  const name = typed && (panel.pictures ? withPictureEnd(typed) : withEnd(typed));
  const there = items.find((item) => item.name === name);
  const refuse = (problem, replaces = '') => (Object.assign(panel, { problem, replaces }), draw());
  if (!name) return refuse('Write a name first.');
  if (name.startsWith('.') || name.includes('/'))
    return refuse('A name cannot begin with a dot or have a slash in it.');
  if (there?.kind === 'folder') return refuse('A folder here has this name already.');
  if (there && panel.replaces !== name)
    return refuse(`“${name}” is here already. If you replace it, it goes to the Trash.`, name);
  answer({ folder, name, path: pathIn(folder, name), replaces: Boolean(there) });
}

export function initEditorDialogs(focusText) {
  goBack = focusText;
  registerActions({
    'editor:answer': (value) => answer(value),
    'editor:folder': openFolder,
    'editor:this-folder': () => answer(panel.folder),
    'editor:pick': (path) => {
      if (!panel.saves) return answer(path);
      const field = $('.file-panel [name="name"]');
      field.value = panel.items.find((item) => item.path === path).name;
      field.focus();
    },
  });
  document.addEventListener('input', ({ target }) => {
    // Another name is another question.
    if (!target.closest('.file-panel') || !(panel.problem || panel.replaces)) return;
    Object.assign(panel, { problem: '', replaces: '' });
    draw();
  });
}
