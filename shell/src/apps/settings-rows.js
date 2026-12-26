/** The rows that the panes of System Settings are made of. */
import { esc, on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { appIcon, symbol } from '../art/icons.js';
import { settingsPanes } from '../data/settings-panes.js';

export const row = (name, control, detail = '') =>
  `<div class="setting"><span>${name}${detail ? `<small>${detail}</small>` : ''}</span>${control}</div>`;
export const button = (action, target, label, disabled = false) =>
  `<button class="text-button" ${on(action, target)} ${disabled ? 'disabled' : ''}>${label}</button>`;
export const group = (...rows) => `<div class="group">${rows.join('')}</div>`;
export const heading = (text) => `<h3>${text}</h3>`;
export const toggle = (key, name, detail) =>
  row(
    name,
    `<button class="switch" role="switch" aria-checked="${prefs[key]}" aria-label="${name}" ${on('pref:toggle', key)}><i></i></button>`,
    detail,
  );
export const slider = (key, name, from, to, min = 0, max = 100, className = '') =>
  row(
    name,
    `<div class="slider-setting"><input type="range" class="${className}" min="${min}" max="${max}" data-pref="${key}" value="${prefs[key]}" style="--value:${((prefs[key] - min) / (max - min)) * 100}%" aria-label="${name}"><div><small>${from}</small><small>${to}</small></div></div>`,
  );
/** A switch that does something other than keeping a preference. */
export const switchRow = (name, isOn, action, detail = '', disabled = false) =>
  row(
    name,
    `<button class="switch" role="switch" aria-checked="${isOn}" aria-label="${name}" ${action} ${disabled ? 'disabled' : ''}><i></i></button>`,
    detail,
  );
/** A menu that does something other than keeping a preference. `attribute` says what it is for. */
export const menuRow = (attribute, name, options, now, detail) =>
  row(
    name,
    `<label class="select"><select ${attribute} aria-label="${name}">${options.map(([id, label]) => `<option value="${id}" ${String(now) === String(id) ? 'selected' : ''}>${label}</option>`).join('')}</select>${symbol('select', 2.2)}</label>`,
    detail,
  );
export const select = (key, name, options, detail) =>
  menuRow(`data-pref="${key}"`, name, options, prefs[key], detail);
/** A time of the day. An empty field changes nothing. */
export const timeField = (key, name) =>
  row(
    name,
    `<input class="setting-field" type="time" data-look="${key}" value="${prefs[key]}" aria-label="${name}">`,
  );
export const problem = (text) =>
  text ? `<p class="setting-problem" role="alert">${esc(text)}</p>` : '';
export const LOOKING = row('Searching…', '');
export const value = (name, text) => row(name, `<span class="value">${text}</span>`);
export const intro = (id, text) => {
  const pane = settingsPanes.find((p) => p.id === id);
  return `<div class="group intro">${paneIcon(pane)}<h2>${pane.name}</h2><p>${text}</p></div>`;
};
export const paneIcon = (pane) => appIcon(pane.glyph, pane.color, true);
