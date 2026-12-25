/** Printers and scanners: what is there, what waits, and adding one. */
import { registerActions, runAction } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { call, system } from '../core/system.js';
import {
  inkLook,
  jobStates,
  offerText,
  paperName,
  printerStates,
  sortedPapers,
} from '../data/printing.js';
import { attempt } from '../shell/device.js';
import { renderWindow, windows } from '../shell/windows.js';
import { choice, openForm, send } from './password-dialog.js';
import { initPrintDialog } from './print-dialog.js';
import { button, group, heading, intro, menuRow, row, switchRow, value } from './settings-rows.js';
import { askComputer, loadComputer, part, partProblem, partRow, workOn } from './warden.js';

const view = {
  state: null,
  found: null,
  looking: false,
  id: '',
  options: null,
  ink: null,
  busy: '',
};
let isShown = () => false;
let timer = 0;
const draw = () => windows.has('settings') && renderWindow('settings');

async function load() {
  clearTimeout(timer);
  if (!system) return;
  view.state = await call('print.state').catch(() => view.state);
  draw();
  // Jobs move on by themselves. Nothing is asked while nobody looks.
  if (view.state?.jobs.length && isShown()) timer = setTimeout(load, 3000);
}

const printers = () => view.state?.printers ?? [];
const current = () => printers().find(({ id }) => id === view.id);

/* ---------- All printers ---------- */

const jobRow = ({ id, name, printer, state, pages }) =>
  row(
    esc(name || 'Document'),
    button('printers:cancel', id, 'Cancel'),
    esc(
      [
        printers().find((one) => one.id === printer)?.name ?? printer,
        jobStates[state],
        pages ? `${pages} page${pages === 1 ? '' : 's'} so far` : '',
      ]
        .filter(Boolean)
        .join(' · '),
    ),
  );

const printerRow = ({ id, name, first, state, problem: trouble }) =>
  row(
    esc(name),
    button('printers:open', id, 'Details…'),
    trouble ||
      (state === 'ready' && first ? 'Used when nothing else is chosen' : printerStates[state]),
  );

function foundRow(offer, i) {
  const { name, known } = offer;
  const add = known
    ? '<span class="value">Added</span>'
    : button('printers:add', i, view.busy === String(i) ? 'Adding…' : 'Add', Boolean(view.busy));
  return row(esc(name), add, esc(offerText(offer)));
}

function addPart() {
  const { found, looking } = view;
  const list = found?.length
    ? found.map(foundRow)
    : found
      ? [value('No printer found', 'Is it on, and in the same network?')]
      : [];
  return (
    heading('Add a printer') +
    group(
      ...list,
      row(
        looking ? 'Looking for printers…' : 'Printers near you',
        looking
          ? '<progress class="working" aria-label="Looking"></progress>'
          : button('printers:look', '', found ? 'Look Again' : 'Look'),
        'In your network and on a cable',
      ),
      row(
        'Printer with an address',
        button('printers:by-address', '', 'Enter…'),
        'In a company, or when it is not found by itself',
      ),
    )
  );
}

export function printersPane() {
  const head = intro('printers', 'Prints from every app, and brings paper into the computer.');
  if (!system) return head + group(value('Printers', 'Only on Universal OS itself'));
  const { state } = view;
  if (!state) return head + group(row('Looking…', ''));
  const older =
    heading('Older devices') +
    group(
      partRow(
        'old-printers',
        'Older printers',
        'Drivers for printers from before about 2010, and for some small laser printers',
        { onlyGet: true },
      ),
      partRow(
        'old-scanners',
        'Older scanners',
        'Drivers for scanners on a cable that cannot scan without one',
        { onlyGet: true },
      ),
    );
  if (!state.ready)
    return `${head}${partProblem()}${group(partRow('printing', 'Printing', 'Works with nearly every printer since 2010, without a driver. Fetched once, because many never print.'))}<p class="setting-note">Saving as a PDF works without it: choose Print… in an app, or press ⌘P.</p>${older}`;
  return (
    head +
    partProblem() +
    (part('printing').on === false
      ? group(partRow('printing', 'Printing', 'It is switched off, so nothing is printed'))
      : '') +
    group(...(printers().length ? printers().map(printerRow) : [value('No printer yet', '')])) +
    (printers().length > 1
      ? group(
          menuRow(
            'data-printer-first',
            'Usual printer',
            printers().map(({ id, name }) => [id, esc(name)]),
            printers().find(({ first }) => first)?.id,
          ),
        )
      : '') +
    (state.jobs.length ? heading('Waiting') + group(...state.jobs.map(jobRow)) : '') +
    addPart() +
    older +
    `<div class="setting-end">${button('printers:remove-all', '', workOn('printing') || 'Remove Printing…', Boolean(workOn('printing')))}</div>`
  );
}

/* ---------- One printer ---------- */

export function printerPane() {
  const printer = current();
  if (!printer) return intro('printers', 'This printer is not there any more.');
  const { options } = view;
  const { id, name, state, first, address, problem: trouble } = printer;
  return (
    intro('printer', '').replace(
      '<h2>Printer</h2><p></p>',
      `<h2>${esc(name)}</h2><p>${esc(trouble || printerStates[state])}</p>`,
    ) +
    group(
      state === 'stopped'
        ? row(
            'Paused',
            button('printers:resume', id, 'Go On'),
            'It stopped after a problem. What waits is printed when it goes on.',
          )
        : '',
      first
        ? value('Usual printer', 'Yes')
        : row('Usual printer', button('printers:first', id, 'Use Always')),
      row('Test page', button('printers:test', id, 'Print')),
    ) +
    inkPart() +
    heading('What it does when you say nothing else') +
    (options
      ? group(
          menuRow(
            'data-printer-paper',
            'Paper',
            sortedPapers(options.papers).map((paper) => [esc(paper), esc(paperName(paper))]),
            options.paper,
          ),
          options.canBoth
            ? switchRow('Print on both sides', options.both, on('printers:both'))
            : '',
          options.canColor ? switchRow('Print in color', options.color, on('printers:color')) : '',
        )
      : group(row('Asking the printer…', ''))) +
    group(value('Address', esc(address))) +
    `<div class="setting-end">${button('printers:remove', id, 'Remove Printer')}</div>`
  );
}

/** Only printers that tell it have this part. */
function inkPart() {
  if (!view.ink?.length) return '';
  const rows = view.ink.map((one) => {
    const { paint, low, text } = inkLook(one);
    return row(
      `<b class="storage-dot ink-dot" style="background:${paint}"></b><span dir="auto">${esc(one.name || 'Cartridge')}</span>`,
      `<span class="setting-buttons"><span class="ink-level"><i style="width:${one.percent ?? 50}%;background:${paint}"></i></span><span class="value${low ? ' ink-low' : ''}">${text}</span></span>`,
    );
  });
  return heading('Ink and toner') + group(...rows);
}

async function open(id) {
  Object.assign(view, { id, options: null, ink: null });
  runAction('settings:open', 'printer');
  const [options, ink] = [call('print.options', id), call('print.ink', id)];
  // A printer that is off lets this one wait, so the other does not wait for it.
  ink
    .then((levels) => {
      if (view.id !== id) return;
      view.ink = levels;
      draw();
    })
    .catch(() => {});
  view.options = await options.catch(() => null);
  draw();
}

async function chooseOption(wish) {
  view.options = { ...view.options, ...wish };
  draw();
  await attempt('Not changed', 'print.choose', view.id, wish);
}

/* ---------- Adding ---------- */

async function look() {
  view.looking = true;
  draw();
  view.found = await call('print.look').catch(() => []);
  view.looking = false;
  draw();
}

async function add(index) {
  const offer = view.found[Number(index)];
  if (!offer.driverless) return chooseDriver(offer);
  view.busy = String(index);
  draw();
  await askComputer('The printer was not added', 'printer-add', {
    name: offer.name,
    address: offer.address,
  });
  view.busy = '';
  offer.known = true;
  load().then(() => (offer.known = printers().some(({ address }) => address === offer.address)));
}

async function chooseDriver({ name, address, model }) {
  if (!part('old-printers').there)
    return openForm('printer-old', {
      title: esc(name),
      text: 'This printer needs a driver of its own. Get “Older printers” further down first, and look again.',
      fields: '',
      go: 'OK',
    });
  // The first words of a model are its maker and series, which is how drivers are listed.
  const words = (model || name).split(' ').slice(0, 3).join(' ');
  const drivers = await call('computer.ask', 'printer-drivers', { text: words }).catch(() => []);
  openForm('printer-driver', {
    title: esc(name),
    text: drivers.length
      ? 'Choose the name that is nearest to your printer.'
      : 'There is no driver for this printer here. The page of its maker may have one.',
    fields: drivers.length
      ? choice(
          'printer-model',
          'Driver',
          drivers.map(({ id, name: label }) => [id, label]),
        )
      : '',
    go: drivers.length ? 'Add' : 'OK',
    data: `data-printer-name="${esc(name)}" data-printer-address="${esc(address)}"`,
  });
}

const ways = [
  ['ipp', 'Every new printer (IPP)'],
  ['socket', 'Older, port 9100'],
  ['lpd', 'Older, LPD'],
];

function askAddress() {
  openForm('printer-address', {
    title: 'Printer with an address',
    text: 'The address is on the display of the printer, or your company knows it.',
    fields: `<input id="printer-host" placeholder="192.168.1.40 or a name" aria-label="Address" autocomplete="off" spellcheck="false" required maxlength="200"><input id="printer-name" placeholder="Name, such as Office" aria-label="Name" autocomplete="off" required maxlength="60">${choice('printer-way', 'Kind', ways)}`,
    go: 'Add',
  });
}

/** People write what they have: a name, a number, or the whole address. */
const fullAddress = (host, way) =>
  /^(ipps?|socket|lpd|https?):\/\//i.test(host)
    ? host.replace(/^http/i, 'ipp')
    : `${way}://${host}${way === 'ipp' ? '/ipp/print' : way === 'lpd' ? '/queue' : ''}`;

async function submitAddress(form) {
  const way = $('#printer-way').value;
  const name = $('#printer-name').value;
  const address = fullAddress($('#printer-host').value.trim(), way);
  if (way !== 'ipp') return chooseDriver({ name, address, model: name });
  if (
    await send(form, 'Asking the printer…', () =>
      call('computer.ask', 'printer-add', { name, address }),
    )
  )
    load();
}

async function submitDriver(form) {
  const driver = $('#printer-model')?.value;
  if (!driver) return runAction('layer:close');
  const { printerName: name, printerAddress: address } = form.dataset;
  if (
    await send(form, 'Adding…', () =>
      call('computer.ask', 'printer-add', { name, address, driver }),
    )
  )
    load();
}

/* ---------- Start ---------- */

export function openPrintersPane() {
  loadComputer();
  load();
}

export function initPrintersPane(isPaneOpen) {
  isShown = isPaneOpen;
  initPrintDialog();
  const after = (work) => work.then(load);
  registerActions({
    'printers:open': open,
    'printers:look': look,
    'printers:add': add,
    'printers:by-address': askAddress,
    'printers:cancel': (id) => after(attempt('Still waiting', 'print.cancel', Number(id))),
    'printers:first': (id) => after(attempt('Not changed', 'print.default', id)),
    'printers:test': (id) => after(attempt('No test page', 'print.test', id)),
    'printers:both': () => chooseOption({ both: !view.options.both }),
    'printers:color': () => chooseOption({ color: !view.options.color }),
    'printers:resume': (id) =>
      after(askComputer('The printer still waits', 'printer-resume', { name: id })),
    'printers:remove': async (id) => {
      await askComputer('The printer is still there', 'printer-remove', { name: id });
      await load();
      runAction('settings:open', 'printers');
    },
    'printers:remove-all': () =>
      after(askComputer('Printing is still there', 'remove', { what: 'printing' })),
  });
  document.addEventListener('change', ({ target }) => {
    if (target.matches('[data-printer-first]')) runAction('printers:first', target.value);
    if (target.matches('[data-printer-paper]')) chooseOption({ paper: target.value });
  });
  document.addEventListener('submit', ({ target }) => {
    const { form } = target.dataset;
    if (form === 'printer-address') submitAddress(target);
    if (form === 'printer-driver') submitDriver(target);
    if (form === 'printer-old') runAction('layer:close');
  });
}
