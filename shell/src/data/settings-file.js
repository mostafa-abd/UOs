/** All settings in one file, to keep them or to take them to another computer. */
import { FORMAT } from '../core/saved.js';

const WHAT = 'universal-os-settings';
const END = '.uos-settings';
/** The largest file that the page can read again. */
const MOST = 1.9e6;

export const isSettingsFile = (name) => name.endsWith(END) || name.endsWith('.json');

/** "Settings, Dec 25.uos-settings" */
export const nameForSettings = (now = new Date()) =>
  `Settings, ${now.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' }).replace(',', '')}${END}`;

/** `parts` is { settings: { format, data }, … }. A picture that is too large stays out. */
export function writeSettingsFile(parts, wallpaper, now = new Date()) {
  const text = (more) =>
    JSON.stringify({ what: WHAT, made: now.toISOString(), format: FORMAT, parts, ...more });
  const whole = text(wallpaper ? { wallpaper } : {});
  if (whole.length <= MOST) return whole;
  const plain = text({});
  if (plain.length <= MOST || !parts.music) return plain;
  // Whoever has heard thousands of songs still gets a file that can be opened.
  const data = { ...parts.music.data };
  delete data.songMarks;
  return text({ parts: { ...parts, music: { ...parts.music, data } } });
}

/** Markup has no place in a choice, and such a file can come from anybody. */
const isPlain = (value) => typeof value !== 'string' || !/[<>"]/.test(value);

/** { parts, wallpaper }, or an error with words for the user. */
export function readSettingsFile(text) {
  let file;
  try {
    file = JSON.parse(text);
  } catch {
    file = null;
  }
  if (file?.what !== WHAT || typeof file.parts !== 'object' || !file.parts)
    throw new Error('This is not a file with settings of Universal OS.');
  const parts = {};
  for (const part of [
    'settings',
    'notes',
    'reminders',
    'calendar',
    'music',
    'automations',
    'apps',
  ]) {
    const { data } = file.parts[part] ?? {};
    if (!data || typeof data !== 'object' || Array.isArray(data)) continue;
    const good = Object.entries(data).filter(([, value]) => isPlain(value));
    parts[part] = { format: file.format, data: Object.fromEntries(good) };
  }
  if (!parts.settings) throw new Error('This file does not contain settings.');
  const picture = String(file.wallpaper ?? '');
  const isPicture = /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(picture);
  return { parts, wallpaper: isPicture ? picture : null };
}

export const partNames = {
  settings: 'Settings',
  notes: 'Notes',
  reminders: 'Reminders',
  calendar: 'Calendar',
  music: 'Playlists',
  automations: 'Automations',
  apps: 'List of apps',
};
