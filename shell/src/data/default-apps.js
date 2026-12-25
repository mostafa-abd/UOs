/**
 * Which app opens what. The kinds are the ones that the bridge knows, see system/src/defaults.rs,
 * in the order of Settings.
 */
export const kinds = [
  ['browser', 'Web browser'],
  ['mail', 'Mail'],
  ['calendar', 'Calendar files'],
  ['contacts', 'Contact files'],
  ['phone', 'Phone links'],
  ['maps', 'Map links'],
  ['music', 'Music'],
  ['video', 'Videos'],
  ['photos', 'Pictures'],
  ['text', 'Text'],
  ['pdf', 'PDF'],
  ['documents', 'Documents'],
  ['tables', 'Tables'],
  ['slides', 'Slides'],
  ['archives', 'Archives'],
  ['fonts', 'Fonts'],
  ['terminal', 'Terminal'],
];

/** The kinds in two parts: links and tools, and files. */
export const parts = [
  ['Links and tools', ['browser', 'mail', 'calendar', 'contacts', 'phone', 'maps', 'terminal']],
  [
    'Files',
    [
      'photos',
      'music',
      'video',
      'text',
      'pdf',
      'documents',
      'tables',
      'slides',
      'archives',
      'fonts',
    ],
  ],
];

/**
 * Two apps can have one name, such as a player from Debian and from Flathub. Then the menu says
 * more of them. `apps` are { id, name, app, own }.
 */
export function namesOf(apps) {
  const count = new Map();
  for (const { name } of apps) count.set(name, (count.get(name) ?? 0) + 1);
  return apps.map((app) =>
    count.get(app.name) > 1 ? `${app.name} (${app.id.replace(/\.desktop$/, '')})` : app.name,
  );
}

/** ".jpg, .jpeg" and so on, but not every end that somebody once used. */
export const endsOf = (ends, most = 6) =>
  ends
    .slice(0, most)
    .map((end) => `.${end}`)
    .join(', ') + (ends.length > most ? '…' : '');
