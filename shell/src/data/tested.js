/**
 * What the app tests saw. scripts/test-apps really installs and starts the apps on Debian 13, with
 * 2 GB of memory and without a graphics card. The list comes with the system, and the system asks
 * for a newer one each day. docs/app-tests.md explains it.
 */
import first from '../../../stores/tested.json' with { type: 'json' };
import { dateText, decimal } from '../core/region.js';
import { storeId } from './store-ids.js';

let tests = first.apps;

/** Takes a newer list, but only when it is one. */
export function setTests(list) {
  if (list?.version === 1 && list.apps && typeof list.apps === 'object') tests = list.apps;
}

const reasons = {
  memory: 'it needs more memory than a computer with 2 GB has',
  window: 'it did not open a window',
  ended: 'it closed again by itself',
  empty: 'its window stayed empty',
  install: 'it could not be installed',
  page: 'its page did not open',
};

const day = (date) =>
  dateText(new Date(`${date}T12:00:00`), { day: 'numeric', month: 'short', year: 'numeric' });

/** Megabytes as people say them: "1.2 GB". */
export const memoryText = (megabytes) =>
  megabytes >= 950 ? `${decimal(megabytes / 1000, 1)} GB` : `${Math.round(megabytes / 10) * 10} MB`;

/** Below this, an app fits next to others on the smallest computer and there is nothing to say. */
const MUCH = 700;

/** The answer of the tests for one app: { works, label, reason, when, version, memory }, or null. */
export function testOf(id) {
  const test = Object.hasOwn(tests, storeId(id)) ? tests[storeId(id)] : null;
  if (!test || !/^20\d\d-\d\d-\d\d$/.test(test.date)) return null;
  const { memory = 0, version = '', problem } = test;
  const when = day(test.date);
  if (test.result === 'works') {
    const needs = memory >= MUCH ? `, requires ${memoryText(memory)} of memory` : '';
    return { works: true, label: `Works${needs}`, reason: problem ?? '', when, version, memory };
  }
  const reason = problem ?? reasons[test.why] ?? 'it did not start';
  return { works: false, label: 'Has problems', reason, when, version, memory };
}
