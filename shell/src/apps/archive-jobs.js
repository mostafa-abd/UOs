/**
 * Long work on archives: a small panel shows how far it is and stops it. Quick work never shows
 * one. The panel lies above the windows and does not keep anybody from working.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { patch } from '../core/patch.js';
import { call, onSystem, system } from '../core/system.js';
import { timeLeft } from '../data/archives.js';

const PATIENCE = 700;
export const STOPPED = 'Stopped';

const jobs = new Map();
/** The bridge outlives a page that is loaded again, so the numbers do not begin at one. */
let nextId = Date.now();

function draw() {
  const shown = [...jobs.values()].filter((job) => job.shown);
  let panel = $('#archive-jobs');
  if (!shown.length) return panel?.remove();
  if (!panel) {
    panel = document.createElement('div');
    panel.id = 'archive-jobs';
    panel.setAttribute('role', 'status');
    document.body.append(panel);
  }
  const rows = shown.map(({ id, title, percent, start, stopping }) => {
    const left = stopping
      ? 'Stopping…'
      : timeLeft(percent, (performance.now() - start) / 1000) || 'Working…';
    const bar = percent
      ? `<div class="job-bar" role="progressbar" aria-valuenow="${Math.round(percent)}" aria-valuemin="0" aria-valuemax="100"><i style="width:${percent.toFixed(1)}%"></i></div>`
      : '<div class="job-bar busy" role="progressbar"><i></i></div>';
    return `<div class="archive-job glass thick" data-key="${id}"><b dir="auto">${esc(title)}</b>${bar}<div><small>${left}</small><button ${on('archives:stop', id)} ${stopping ? 'disabled' : ''}>Cancel</button></div></div>`;
  });
  patch(panel, rows.join(''));
}

/** Asks the bridge for work and answers with its result. Its failure can be `STOPPED`. */
export async function runJob(name, wish, title) {
  const id = nextId++;
  const job = { id, title, percent: 0, start: performance.now(), shown: false };
  jobs.set(id, job);
  const timer = setTimeout(() => ((job.shown = true), draw()), PATIENCE);
  try {
    return await call(name, { ...wish, job: id });
  } finally {
    clearTimeout(timer);
    jobs.delete(id);
    draw();
  }
}

export function initArchiveJobs() {
  registerActions({
    'archives:stop': (id) => {
      const job = jobs.get(Number(id));
      if (!job) return;
      job.stopping = true;
      draw();
      call('archives.stop', job.id).catch(() => {});
    },
  });
  if (!system) return;
  onSystem('archive', ({ job: id, percent }) => {
    const job = jobs.get(id);
    if (!job) return;
    job.percent = percent;
    if (job.shown) draw();
  });
}
