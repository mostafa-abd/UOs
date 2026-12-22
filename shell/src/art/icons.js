import { prefs } from '../core/prefs.js';
import { glyphs, SQUIRCLE } from './glyphs.js';
import { symbols } from './symbols.js';

let counter = 0;
const nextId = () => `art${counter++}`;

export const folderColors = {
  auto: '#46b4f0',
  purple: '#a877e0',
  pink: '#f07db0',
  orange: '#f5a04a',
  green: '#3ccb63',
  graphite: '#93979f',
};
const folderColor = () => folderColors[prefs.folderColor] ?? folderColors.auto;

/** A line symbol that takes the color of the text around it. */
export const symbol = (name, weight = 1.8) =>
  `<svg class="symbol" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${weight}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${symbols[name]}"/></svg>`;

const styles = {
  dark: ['#47484e', '#17181b'],
  clear: ['#d6d8dda6', '#94979fa6'],
  tinted: ['color-mix(in srgb, var(--accent), white 30%)', 'var(--accent)'],
};

function calendarGlyph() {
  const now = new Date();
  const day = now.toLocaleString('en', { weekday: 'short' });
  const plain = prefs.iconStyle === 'default';
  return `<text x="32" y="22" text-anchor="middle" font-size="12" font-weight="600" fill="${plain ? '#f0382e' : '#ff8a80'}">${day}</text><text x="32" y="50" text-anchor="middle" font-size="31" fill="${plain ? '#1d1d1f' : '#fff'}">${now.getDate()}</text>`;
}

/** Draws an app icon. `fixed` keeps its own colors whatever icon style is chosen. */
export function appIcon(glyph, colors, fixed = false) {
  const id = nextId();
  const [top, bottom] = (!fixed && styles[prefs.iconStyle]) || colors;
  const art = glyph === 'calendar' ? calendarGlyph() : glyphs[glyph];
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><defs><linearGradient id="${id}" x2="0" y2="1"><stop style="stop-color:${top}"/><stop offset="1" style="stop-color:${bottom}"/></linearGradient><linearGradient id="${id}e" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".6"/><stop offset=".3" stop-color="#fff" stop-opacity=".12"/><stop offset="1" stop-color="#fff" stop-opacity=".22"/></linearGradient></defs><path d="${SQUIRCLE}" fill="url(#${id})"/>${art}<path d="${SQUIRCLE}" fill="none" stroke="url(#${id}e)" stroke-width=".9" transform="translate(.45 .45) scale(.986)"/></svg>`;
}

export function folderIcon(mark) {
  const id = nextId();
  const color = folderColor();
  const emboss = mark
    ? `<g transform="translate(20.500 27) scale(.96)" fill="none" stroke-width="1.700" stroke-linecap="round" stroke-linejoin="round"><path d="${symbols[mark]}" stroke="#fff" stroke-opacity=".35" transform="translate(0 .9)"/><path d="${symbols[mark]}" style="stroke:color-mix(in srgb,${color},#003a66 38%)"/></g>`
    : '';
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><linearGradient id="${id}" x2="0" y2="1"><stop style="stop-color:color-mix(in srgb,${color},white 24%)"/><stop offset="1" style="stop-color:${color}"/></linearGradient><path d="M3 15a5 5 0 0 1 5-5h13c2 0 3 .5 4.200 1.700l2 2c.9.900 2 1.300 3.300 1.300H56a5 5 0 0 1 5 5v14H3z" style="fill:color-mix(in srgb,${color},#004a80 22%)"/><path d="M6 19h52v8H6z" fill="#fff"/><rect x="3" y="21.500" width="58" height="35" rx="4.500" fill="url(#${id})"/><path d="M7 22h50" stroke="#fff" stroke-opacity=".45" stroke-width=".8"/>${emboss}</svg>`;
}

export const fileIcon = (label, color) =>
  `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><path d="M17 4h22l13 13v38a5 5 0 0 1-5 5H17a5 5 0 0 1-5-5V9a5 5 0 0 1 5-5z" fill="#fff" stroke="#d2d4da"/><path d="M39 4l13 13H43a4 4 0 0 1-4-4z" fill="#e6e8ec"/><text x="32" y="47" text-anchor="middle" font-size="12" font-weight="700" fill="${color}">${label}</text></svg>`;

export const diskIcon = () =>
  '<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><path d="M14 13a4 4 0 0 1 4-3h28a4 4 0 0 1 4 3l8 27H6z" fill="#e9ecf1"/><rect x="6" y="38" width="52" height="16" rx="5" fill="#b4bbc7"/><circle cx="50" cy="46" r="2.300" fill="#35c759"/></svg>';

const crumpled =
  '<path d="m15 14 5-9 8 4 7-6 7 7 6-1 2 6z" fill="#f4f5f8"/><path d="m20 5 5 9m10-11-3 11m10-4-4 5" stroke="#c3c8d2" fill="none"/>';

export const trashIcon = (full = false) =>
  `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><path d="M11 12h42l-5 43a6 6 0 0 1-6 5H22a6 6 0 0 1-6-5z" fill="#fff" fill-opacity=".34"/><path d="M11 12h42l-5 43a6 6 0 0 1-6 5H22a6 6 0 0 1-6-5z" fill="#7d828c" fill-opacity=".16" stroke="#6b707a" stroke-opacity=".45"/><path d="m21 20 3 32M32 20v32M43 20l-3 32" stroke="#6b707a" stroke-opacity=".38" stroke-width="2.400" stroke-linecap="round"/><rect x="8" y="7" width="48" height="6.500" rx="3.200" fill="#fff" fill-opacity=".8" stroke="#6b707a" stroke-opacity=".4"/>${full ? crumpled : ''}</svg>`;

export const avatar = (initials, hue = 210) =>
  `<span class="avatar" style="--hue:${hue}" aria-hidden="true">${initials}</span>`;
