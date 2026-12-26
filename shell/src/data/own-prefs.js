/**
 * Settings that only one app shows, with the app. When one changes, its window is drawn again and
 * nothing else. The first word of most of them is the app.
 */
export const ownPrefs = {
  ...{ calcMode: 'calculator', calcRadians: 'calculator', calcProgram: 'calculator' },
  ...{ calcConvert: 'calculator', calcHistory: 'calculator', calcHistoryShown: 'calculator' },
  calcRates: 'calculator',
  ...{
    cameraMirror: 'camera',
    cameraFlip: 'camera',
    cameraTimer: 'camera',
    cameraDevice: 'camera',
  },
  ...{ alarms: 'clock', timers: 'clock', worldClocks: 'clock', stopwatch: 'clock' },
  ...{ photoAlbums: 'photos', slideSeconds: 'photos', signature: 'photos' },
  ...{ dictionaryRecent: 'dictionary', translateLanguages: 'dictionary' },
  ...{ mapPlaces: 'maps', tipsFrom: 'tips', scanChoice: 'scanner' },
  ...{ drawingDesk: 'drawing', drawingColors: 'drawing' },
  ...{ drawingLayers: 'drawing', drawingGrid: 'drawing' },
  ...{ playlists: 'music', songMarks: 'music', musicShuffle: 'music', musicRepeat: 'music' },
  automations: 'automations',
  ...{ stickies: 'stickies', noteFolders: 'notes' },
  terminalLook: 'terminal',
};
