import { registerActions } from '../core/actions.js';
import { on } from '../core/dom.js';
import { symbol } from '../art/icons.js';
import { notify } from '../shell/notifications.js';
import { renderWindow } from '../shell/windows.js';
import { demoNote, toolGroup } from './ui.js';

const state = { verticalTabs: false };
const favorites = [
  ['Docs', '#0a84ff'],
  ['Forum', '#ff9500'],
  ['Source', '#1c1c1e'],
  ['Hardware', '#34c759'],
  ['News', '#ff3b30'],
  ['Design', '#af52de'],
  ['Help', '#5e5ce6'],
  ['Downloads', '#00a5c8'],
];

const render = () => ({
  className: 'browser',
  leading:
    toolGroup([
      {
        action: 'browser:tabs',
        label: 'Vertical tabs',
        icon: 'sidebar',
        pressed: state.verticalTabs,
      },
    ]) +
    toolGroup([
      { action: 'browser:demo', label: 'Back', icon: 'back', disabled: true },
      { action: 'browser:demo', label: 'Forward', icon: 'forward', disabled: true },
    ]),
  heading: `<button class="address" ${on('browser:demo')}>${symbol('search', 2)}<span>Search or enter website name</span></button>`,
  tools: toolGroup([
    { action: 'browser:demo', label: 'Share', icon: 'share' },
    { action: 'browser:demo', label: 'New tab', icon: 'plus' },
  ]),
  sidebar: state.verticalTabs
    ? `<nav><h3>Tabs</h3><button aria-current="page" ${on('browser:demo')}>${symbol('star')}<span>Start Page</span></button></nav>`
    : undefined,
  body: `<div class="start-page"><h2>Favorites</h2><div class="favorites">${favorites
    .map(
      ([name, color]) =>
        `<button ${on('browser:demo')}><i style="background:${color}">${name[0]}</i><span>${name}</span></button>`,
    )
    .join(
      '',
    )}</div><h2>Privacy Report</h2><div class="card privacy">${symbol('lock', 2)}<p>Known trackers will be blocked by default. This page shows no real browsing data.</p></div>${demoNote('Web pages do not load in this prototype.')}</div>`,
});

export const browser = {
  render,
  init: () =>
    registerActions({
      'browser:tabs': () => {
        state.verticalTabs = !state.verticalTabs;
        renderWindow('browser');
      },
      'browser:demo': () =>
        notify('browser', 'Browser', 'Web pages do not load in this prototype.'),
    }),
};
