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
  const stop = (color, opacity, offset = 0) =>
    `<stop offset="${offset}" stop-color="${color}" stop-opacity="${opacity}"/>`;
  const down = (name, stops) =>
    `<linearGradient id="${id}${name}" x2="0" y2="1">${stops}</linearGradient>`;
  const defs =
    down('', `<stop style="stop-color:${top}"/><stop offset="1" style="stop-color:${bottom}"/>`) +
    down('w', stop('#fff', 1) + stop('#fff', 0.8, 1)) +
    down('s', stop('#001', 0.04) + stop('#001', 0.2, 1)) +
    // Light falls on the top left edge and leaves at the bottom right.
    `<linearGradient id="${id}e" x2="1" y2="1">${stop('#fff', 0.85)}${stop('#fff', 0.12, 0.35)}${stop('#fff', 0.06, 0.65)}${stop('#fff', 0.55, 1)}</linearGradient>` +
    `<clipPath id="${id}c"><path d="${SQUIRCLE}"/></clipPath>`;
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><defs>${defs}</defs><path d="${SQUIRCLE}" fill="url(#${id})"/>${art.replaceAll('@', id)}<path d="${SQUIRCLE}" fill="none" stroke="#000" stroke-opacity=".1" stroke-width=".6"/><path d="${SQUIRCLE}" fill="none" stroke="url(#${id}e)" stroke-width="1" transform="translate(.55 .55) scale(.983)"/></svg>`;
}

/** An icon from another store. Loose icons get a white tile, so all of them have the same shape. */
export function imageIcon(url, loose) {
  const id = nextId();
  const [at, size] = loose ? [9, 46] : [0, 64];
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><clipPath id="${id}"><path d="${SQUIRCLE}"/></clipPath><path d="${SQUIRCLE}" fill="#fff"/><g clip-path="url(#${id})"><image href="${url}" x="${at}" y="${at}" width="${size}" height="${size}" preserveAspectRatio="xMidYMid slice"/></g><path d="${SQUIRCLE}" fill="none" stroke="#000" stroke-opacity=".1" stroke-width=".6"/></svg>`;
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

/** The disk of the system is grey. One that is plugged in is orange, and a disc is round. */
export function diskIcon(kind = 'inside') {
  if (kind === 'disc')
    return '<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="26" fill="#dfe3ea"/><path d="M32 6a26 26 0 0 1 24 16L38 29a8 8 0 0 0-6-5zM32 58A26 26 0 0 1 8 42l18-7a8 8 0 0 0 6 5z" fill="#fff" fill-opacity=".75"/><circle cx="32" cy="32" r="9" fill="#b4bbc7"/><circle cx="32" cy="32" r="4" fill="#6b707a"/></svg>';
  const [top, front] = kind === 'outside' ? ['#ffc46b', '#f09a2a'] : ['#e9ecf1', '#b4bbc7'];
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><path d="M14 13a4 4 0 0 1 4-3h28a4 4 0 0 1 4 3l8 27H6z" fill="${top}"/><rect x="6" y="38" width="52" height="16" rx="5" fill="${front}"/><circle cx="50" cy="46" r="2.300" fill="#35c759"/></svg>`;
}

/** A frosted bin without a lid. */
export function trashIcon(full = false) {
  const id = nextId();
  const paper = full
    ? '<path d="m15.500 13 3.500-7 7 3 6.500-6 7 5.500 6-1 3 6.500z" fill="#fbfbfd"/><path d="m20 6.500 4 7M32.500 3.500 30 13M41 8.500 38 13.500" stroke="#c3c8d2" fill="none"/>'
    : '';
  return `<svg class="icon" viewBox="0 0 64 64" aria-hidden="true"><linearGradient id="${id}" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".66"/><stop offset="1" stop-color="#d4d8df" stop-opacity=".5"/></linearGradient>${paper}<path d="M10.500 11h43l-4.300 43.200a6 6 0 0 1-6 5.300H20.800a6 6 0 0 1-6-5.300z" fill="url(#${id})" stroke="#fff" stroke-opacity=".7" stroke-width=".9"/><path d="M12 24h40M13.300 37h37.400M14.500 49h35M22 15l3 41M32 15v41M42 15l-3 41" stroke="#6b707a" stroke-opacity=".2" stroke-width="1.300"/><rect x="8.500" y="8.500" width="47" height="5" rx="2.500" fill="#fff" fill-opacity=".82" stroke="#6b707a" stroke-opacity=".3" stroke-width=".7"/></svg>`;
}

export const avatar = (initials, hue = 210) =>
  `<span class="avatar" style="--hue:${hue}" aria-hidden="true">${initials}</span>`;
