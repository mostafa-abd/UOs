/** All pictures or all music in a folder of the user, however deep, for Photos and Music. */
import { call, system } from '../core/system.js';
import { findHome } from './home-files.js';

/** `onChange` runs when files were added, changed or removed. */
export function library(place, kind, onChange) {
  const state = { items: [], loaded: false, error: null };
  let asked = false;
  let mark = '';

  async function refresh() {
    asked = true;
    try {
      const [found] = await Promise.all([call('files.collect', place, kind), findHome()]);
      const next = JSON.stringify(found);
      if (state.loaded && next === mark) return;
      mark = next;
      Object.assign(state, { items: found, loaded: true, error: null });
    } catch (error) {
      Object.assign(state, { loaded: true, error: error.message });
    }
    onChange();
  }

  return {
    state,
    refresh,
    /** Reads the files when the app is drawn for the first time, not at the start of the system. */
    need: () => asked || refresh(),
    /** Reads them again when the shell gets the focus back. Before the first need, nothing is read. */
    follow: () => system && addEventListener('focus', () => asked && refresh()),
  };
}
