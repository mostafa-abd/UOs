/**
 * What apps of the shell offer in the menu of their icon: [name, action, value]. The action starts
 * when the window of the app is open. Real apps say it in their own entry, see app_menu.rs.
 */
const own = {
  calendar: [['New Event…', 'calendar:new']],
  contacts: [['New Contact', 'contacts:new']],
  editor: [['New', 'editor:new']],
  mail: [['New Message', 'mail:compose']],
  maps: [['Directions', 'maps:way']],
  notes: [['New Note', 'notes:new']],
  reminders: [['New Reminder', 'reminders:new']],
  screenshot: [
    ['Picture of the Whole Screen', 'capture:picture'],
    ['Picture of a Part', 'capture:area'],
    ['Record the Screen…', 'capture:tools'],
  ],
  stickies: [['New Sticky Note', 'stickies:new']],
};
/** These need no window of the app. */
const alone = ['screenshot'];

/** Programs that the bridge starts in a way of its own. */
const programs = {
  browser: [
    ['New Window', 'new-window'],
    ['New Private Window', 'new-private-window'],
  ],
  terminal: [['New Window', 'new-window']],
};

export const ownActions = (id) =>
  (own[id] ?? []).map(([name, action, value = '']) => ({
    name,
    action: 'dock:do',
    value: [action, alone.includes(id) ? '' : id, value].join(' ').trimEnd(),
  }));

/** `list` is what the entry of a real app offers: { id, name }. */
export const realActions = (id, list = []) =>
  [...(programs[id] ?? []).map(([name, action]) => ({ id: action, name })), ...list].map((one) => ({
    name: one.name,
    action: 'dock:act',
    value: `${id} ${one.id}`,
  }));

/** Files with the same name also get the name of their folder. */
export function namedFiles(files) {
  const count = new Map();
  for (const { name } of files) count.set(name, (count.get(name) ?? 0) + 1);
  return files.map((file) => {
    const folder = file.path.split('/').at(-2);
    return {
      ...file,
      label: count.get(file.name) > 1 && folder ? `${file.name} — ${folder}` : file.name,
    };
  });
}
