/**
 * What was chosen while installing goes along into the new system: the language, the region and
 * what makes the computer easier to use. The installer and the keeper only know these names.
 */

/** The name in the installer, the setting behind it and what it becomes, and words for people. */
export const helps = [
  ['large-text', 'textSize', 125, 'Larger text', ''],
  ['contrast', 'moreContrast', true, 'More contrast', 'Clear edges and stronger colors'],
  ['large-pointer', 'pointerSize', 48, 'Larger pointer', ''],
  [
    'reader',
    'reader',
    true,
    'Screen reader',
    'Reads aloud what is on the screen. Requires the internet once',
  ],
  [
    'keyboard',
    'screenKeyboard',
    true,
    'Keyboard on the screen',
    'Type with the pointer or a finger',
  ],
  ['sticky', 'stickyKeys', true, 'Sticky keys', 'Press the keys of a shortcut one after another'],
  ['still', 'reduceMotion', true, 'Less motion', ''],
  ['mono', 'monoSound', true, 'Mono sound', 'Both ears hear all sounds'],
];

/** Those that are on, by the names of the installer. */
export const helpsIn = (prefs, defaults) =>
  helps.filter(([, key]) => prefs[key] !== defaults[key]).map(([id]) => id);

/** The settings that belong to what the installer kept: { language, region, helps }. */
export function settingsFrom({ language, region, helps: chosen = [] } = {}, languages = {}) {
  const settings = {};
  if (language in languages) settings.language = language;
  if (/^[A-Z]{2}$/.test(region ?? '')) settings.region = region;
  for (const [id, key, wanted] of helps) if (chosen.includes(id)) settings[key] = wanted;
  return settings;
}
