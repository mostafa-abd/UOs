/** The shortcuts of the everyday apps, for shortcuts.js. The first word of an id is the app. */
const menu = (id, name, keys, ...run) => ({ id, name, keys: [keys], run, inside: [] });

export const everydayShortcuts = {
  name: 'More for Notes, Reminders, Camera, Voice Recorder, Clock, Contacts and Calculator',
  local: true,
  list: [
    menu('stickies-new', 'Sticky Notes: new note', '⌘N', 'stickies:new'),
    menu('notes-folder', 'Notes: new folder', '⇧⌘N', 'notes:folder-new'),
    menu('notes-delete', 'Notes: delete note', '⌘⌫', 'notes:delete'),
    menu('notes-find', 'Notes: find in all notes', '⌥⌘F', 'notes:find'),
    ...[
      ['head', 'heading', '⇧⌘H'],
      ['subhead', 'subheading', '⇧⌘J'],
      ['body', 'body', '⇧⌘B'],
      ['bold', 'bold', '⌘B'],
      ['italic', 'italic', '⌘I'],
      ['underline', 'underline', '⌘U'],
      ['strike', 'strikethrough', '⇧⌘X'],
      ['check', 'checklist', '⇧⌘L'],
      ['bullet', 'bulleted list', '⇧⌘7'],
      ['number', 'numbered list', '⇧⌘9'],
    ].map(([style, name, keys]) =>
      menu(`notes-${style}`, `Notes: ${name}`, keys, 'notes:format', style),
    ),
    menu('reminders-list', 'Reminders: new list', '⇧⌘N', 'reminders:list-new'),
    ...['Today', 'Scheduled', 'All', 'Flagged', 'Completed'].map((name, i) =>
      menu(
        `reminders-${name.toLowerCase()}`,
        `Reminders: ${name.toLowerCase()}`,
        `⌘${i + 1}`,
        'reminders:list',
        name === 'Completed' ? 'done' : name.toLowerCase(),
      ),
    ),
    menu('camera-photo', 'Camera: photo', '⌘1', 'camera:mode', 'photo'),
    menu('camera-film', 'Camera: film', '⌘2', 'camera:mode', 'film'),
    menu('voice-record', 'Voice Recorder: record or stop', '⌘N', 'voice:record'),
    menu('voice-trash', 'Voice Recorder: move to Trash', '⌘⌫', 'voice:trash'),
    menu('contacts-new', 'Contacts: new contact', '⌘N', 'contacts:new'),
    menu('contacts-edit', 'Contacts: edit', '⌘E', 'contacts:edit'),
    menu('contacts-delete', 'Contacts: delete', '⌘⌫', 'contacts:delete'),
    menu('clock-alarm', 'Clock: new alarm', '⌘N', 'clock:alarm', ''),
    menu('clock-world', 'Clock: world clock', '⌘1', 'clock:tab', 'world'),
    menu('clock-alarms', 'Clock: alarms', '⌘2', 'clock:tab', 'alarms'),
    menu('clock-stopwatch', 'Clock: stopwatch', '⌘3', 'clock:tab', 'stopwatch'),
    menu('clock-timers', 'Clock: timers', '⌘4', 'clock:tab', 'timers'),
    menu('calculator-basic', 'Calculator: basic', '⌘1', 'calculator:mode', 'basic'),
    menu('calculator-scientific', 'Calculator: scientific', '⌘2', 'calculator:mode', 'scientific'),
    menu('calculator-program', 'Calculator: programmer', '⌘3', 'calculator:mode', 'program'),
    menu('calculator-convert', 'Calculator: convert', '⌘4', 'calculator:mode', 'convert'),
  ],
};
