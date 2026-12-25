/** Long work on archives, which job-panel.js shows. */
import { call, onSystem, system } from '../core/system.js';
import { endJob, startJob, tellJob } from './job-panel.js';

export const STOPPED = 'Stopped';

/** Asks the bridge for work and answers with its result. Its failure can be `STOPPED`. */
export async function runJob(name, wish, title) {
  const job = startJob({ title, stop: (id) => call('archives.stop', id).catch(() => {}) });
  try {
    return await call(name, { ...wish, job: job.id });
  } finally {
    endJob(job);
  }
}

export function initArchiveJobs() {
  if (system) onSystem('archive', ({ job, percent }) => tellJob(job, { percent }));
}
