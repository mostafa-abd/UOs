const { contextBridge, ipcRenderer } = require('electron');

/** The only things the shell can ask of the app around it. */
contextBridge.exposeInMainWorld('host', {
  powerOff: () => ipcRenderer.send('power-off'),
  paste: () => ipcRenderer.send('paste'),
  /** Searches a real store: 'linux', 'microsoft' or 'apple'. */
  searchStore: (store, words) => ipcRenderer.invoke('store:search', store, words),
  /** Finds versions of an app from a search that run on this computer. */
  otherVersions: (id) => ipcRenderer.invoke('store:versions', id),
});
