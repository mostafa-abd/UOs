/**
 * The samples of the catalog have short names. This is what they are called in the real stores:
 * "linux-" and the name at Flathub, "web-" and the name in stores/web-apps.js, or "android-" and
 * the name of the package.
 */
const storeIds = {
  vlc: 'linux-org.videolan.VLC',
  libreoffice: 'linux-org.libreoffice.LibreOffice',
  gimp: 'linux-org.gimp.GIMP',
  code: 'linux-com.visualstudio.code',
  krita: 'linux-org.kde.krita',
  kden: 'linux-org.kde.kdenlive',
  steam: 'linux-com.valvesoftware.Steam',
  blender: 'linux-org.blender.Blender',
  wa: 'web-whatsapp',
  photopea: 'web-photopea',
  play: 'android-com.android.vending',
  tg: 'android-org.telegram.messenger',
};
const shellIds = Object.fromEntries(Object.entries(storeIds).map(([id, real]) => [real, id]));

export const storeId = (id) => storeIds[id] ?? id;

/** The other way round, so an app has one name in the shell wherever it was found. */
export const shellId = (id) => shellIds[id] ?? id;

/** The name of a Linux app at Flathub, or null for every other app. */
export const flathubId = (id) => /^linux-(.+)$/.exec(storeId(id))?.[1] ?? null;

/** The package of an Android app, or null for every other app. */
export const androidId = (id) => /^android-(.+)$/.exec(storeId(id))?.[1] ?? null;

/** A Windows program on this computer. It came from an installer and not from a store. */
export const isWindowsProgram = (id) => String(id).startsWith('win-');

export const isWebApp = (id) => storeId(id).startsWith('web-');
