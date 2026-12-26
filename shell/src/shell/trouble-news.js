/**
 * Tells when a program of ours stopped by itself, and offers to show a report about it. Nothing is
 * sent from here.
 */
import { runAction } from '../core/actions.js';
import { prefs, setPref } from '../core/prefs.js';
import { call, screenIsLocked, system } from '../core/system.js';
import { stopToTell, titleOfStop } from '../data/report.js';
import { notify } from './notifications.js';

/** Most of the time nothing has happened, and the desktop itself is noticed at the next start. */
const PAUSE = 60 * 60 * 1000;

async function look() {
  if (!screenIsLocked() && !document.hidden) {
    const stop = stopToTell(await call('report.trouble').catch(() => []), prefs.troubleTold);
    if (stop) {
      setPref('troubleTold', { ...prefs.troubleTold, [stop.program]: stop.time });
      notify(
        'report',
        titleOfStop(stop.program),
        'You can report it to help improve the system. Nothing is sent without your approval.',
        {
          actions: [['show', 'Show Report…']],
          act: () => runAction('report:open', `${stop.program} ${stop.time}`),
        },
      );
    }
  }
  setTimeout(look, PAUSE);
}

export function initTroubleNews() {
  // The desktop comes first.
  if (system) setTimeout(look, 40000);
}
