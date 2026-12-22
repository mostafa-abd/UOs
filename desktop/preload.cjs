const { contextBridge, ipcRenderer } = require('electron');

/** The only thing the shell can ask of the app around it. */
contextBridge.exposeInMainWorld('host', { powerOff: () => ipcRenderer.send('power-off') });
