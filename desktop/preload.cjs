const { contextBridge, ipcRenderer } = require('electron');

/** The only things the shell can ask of the app around it. */
contextBridge.exposeInMainWorld('host', {
  powerOff: () => ipcRenderer.send('power-off'),
  paste: () => ipcRenderer.send('paste'),
});
