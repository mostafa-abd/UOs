/** The shortcuts of the everyday apps, for shortcuts.js. The first word of an id is the app. */
const menu = (id, name, keys, ...run) => ({ id, name, keys: [keys], run, inside: [] });

export const everydayShortcuts = {
  name: 'Camera, Voice Recorder and Clock',
  local: true,
  list: [
    menu('camera-photo', 'Camera: photo', '⌘1', 'camera:mode', 'photo'),
    menu('camera-film', 'Camera: film', '⌘2', 'camera:mode', 'film'),
    menu('voice-record', 'Voice Recorder: record or stop', '⌘N', 'voice:record'),
    menu('voice-trash', 'Voice Recorder: move to Trash', '⌘⌫', 'voice:trash'),
  ],
};
